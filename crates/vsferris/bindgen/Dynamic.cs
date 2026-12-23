// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System.Reflection;
using System.Text;

namespace Bindgen;

// What only exists once a type argument is chosen (generic methods and types), and members naming
// types C# mods cannot name. Their typed Rust goes through one invoker that finds the member at
// run time and passes every value as an object.
internal sealed partial class Emitter
{
    private enum Form { Plain, Str, Generic, Object, Items, Collection, Delegate }

    // One C# type as a dynamic signature spells it in Rust.
    private sealed class Dyn
    {
        public Form Form;
        // The owned type, without any optionality.
        public string Rust;
        public Dyn Element;
        public List<Dyn> Parameters;
        public Dyn Result;
        public bool Present;
    }

    private const string AnyObject = "crate::rt::Object";

    private enum Operation { Call, Subscribe, GetField, SetField, Construct }

    private Dyn Describe(Type type, TypeDef context, int depth = 0)
    {
        if (type.IsByRef) type = type.GetElementType();
        var opaque = new Dyn { Form = Form.Object, Rust = AnyObject };
        if (depth > 3) return opaque;
        if (type.IsGenericParameter) return new Dyn { Form = Form.Generic, Rust = type.Name };
        if (type.IsArray && type.GetArrayRank() == 1) return Sequence(type.GetElementType());
        if (type.IsGenericType)
        {
            var open = type.GetGenericTypeDefinition();
            var arguments = type.GetGenericArguments();
            if (open == typeof(ReadOnlySpan<>) && arguments[0] == typeof(char)) return new Dyn { Form = Form.Str, Rust = "String" };
            if (open == typeof(Nullable<>)) return Describe(arguments[0], context, depth + 1);
            if (open == typeof(Span<>) || open == typeof(ReadOnlySpan<>) || open == typeof(List<>) || open == typeof(IList<>)
                || open == typeof(IEnumerable<>) || open == typeof(ICollection<>) || open == typeof(IReadOnlyList<>)
                || open == typeof(IReadOnlyCollection<>))
                return Sequence(arguments[0]);
            if (open == typeof(Dictionary<,>) || open == typeof(IDictionary<,>) || open == typeof(IReadOnlyDictionary<,>))
                return Collection("Map", arguments);
            if (open == typeof(HashSet<>) || open == typeof(ISet<>)) return Collection("Set", arguments);
        }
        if (typeof(Delegate).IsAssignableFrom(type))
        {
            var invoke = type.GetMethod("Invoke");
            if (invoke == null || depth > 0 || invoke.GetParameters().Any(p => p.ParameterType.IsByRef || p.ParameterType.IsByRefLike)
                || invoke.ReturnType.IsByRef)
                return opaque;
            return new Dyn
            {
                Form = Form.Delegate,
                Rust = AnyObject,
                Parameters = invoke.GetParameters().Select(p =>
                {
                    var described = Describe(p.ParameterType, context, depth + 1);
                    described.Present = described.Form is not (Form.Object or Form.Collection) || Types.PresentInCallbacks(p.ParameterType);
                    return described;
                }).ToList(),
                Result = invoke.ReturnType == typeof(void) ? null : Describe(invoke.ReturnType, context, depth + 1),
            };
        }
        if (type.IsGenericType && model.Wrappers.TryGetValue(type.GetGenericTypeDefinition(), out var wrapper)
            && Model.Implies(context?.Feature, wrapper.Feature))
        {
            var arguments = type.GetGenericArguments().Select(a => Describe(a, context, depth + 1)).ToList();
            return new Dyn { Form = Form.Object, Rust = wrapper.Path + "<" + string.Join(", ", arguments.Select(a => a.Rust)) + ">" };
        }
        if (type.ContainsGenericParameters) return opaque;
        if (!Model.IsPublicType(type))
            return type.IsEnum ? new Dyn { Form = Form.Plain, Rust = "i32" } : opaque;

        var kind = model.Classify(type, context, out _);
        if (kind == null) return opaque;
        return kind.Shape switch
        {
            Shape.Str => new Dyn { Form = Form.Str, Rust = "String" },
            Shape.Enum => new Dyn { Form = Form.Plain, Rust = Types.Bare(kind) },
            Shape.Object => new Dyn { Form = Form.Object, Rust = Types.Bare(kind) },
            Shape.List or Shape.Map or Shape.Set => new Dyn { Form = Form.Collection, Rust = Types.Bare(kind) },
            Shape.Delegate or Shape.Array or Shape.Nullable or Shape.Void => opaque,
            _ => new Dyn { Form = Form.Plain, Rust = Types.Bare(kind) },
        };

        Dyn Sequence(Type element)
        {
            var item = Describe(element, context, depth + 1);
            return new Dyn { Form = Form.Items, Rust = "crate::collections::List<" + item.Rust + ">", Element = item };
        }

        Dyn Collection(string name, Type[] arguments) => new()
        {
            Form = Form.Collection,
            Rust = $"crate::collections::{name}<{string.Join(", ", arguments.Select(a => Describe(a, context, depth + 1).Rust))}>",
        };
    }

    private static string Signature(MethodBase method) =>
        string.Join(",", method.GetParameters().Select(p => p.ParameterType.ToString()));

    // The names of a type and a method's type arguments, the type's first.
    private sealed class Late
    {
        public Type Declaring;
        public string Member;
        public Operation Operation = Operation.Call;
        public string Signature = "";
        public List<Type> TypeArguments = new();
        public Type[] MethodGenerics = Type.EmptyTypes;
        // A static class' extension receives its object as a first argument.
        public bool Receiver;
        public List<(string Name, Type Type, bool Out, bool ByRef, bool NullDefault)> Parameters = new();
        public Type Result;
        public bool Required;
        public string Name;
        public string Doc;
        public bool Deprecated;
        public string Obsolete;
    }

    private static string Claimed(HashSet<string> used, string name)
    {
        name = Names.Identifier(Naming.Member(name));
        while (!used.Add(name)) name += "_";
        return name;
    }

    private void EmitDynamic(TypeDef context, Late binding, StringBuilder body)
    {
        var before = new StringBuilder();
        var after = new StringBuilder();
        var arguments = new List<string>();
        var values = new List<string>();
        var outputs = new List<string>();
        var outputTypes = new List<string>();
        if (binding.Receiver) arguments.Add("&self");

        for (var i = 0; i < binding.Parameters.Count; i++)
        {
            var (name, type, isOut, byRef, nullDefault) = binding.Parameters[i];
            var described = Describe(type, context);
            var value = "a" + i;
            values.Add(value + ".raw()");
            var optional = described.Form is Form.Object or Form.Collection or Form.Items or Form.Generic;
            var owned = optional ? $"Option<{described.Rust}>" : described.Rust;
            if (isOut)
            {
                before.Append($"        let {value} = crate::rt::no_value();\n");
                outputs.Add($"crate::rt::value_of::<{described.Rust}>(crate::rt::out_value(outs[{i}]))" + (optional ? "" : ".unwrap_or_default()"));
                outputTypes.Add(owned);
                continue;
            }
            if (byRef)
            {
                arguments.Add($"{name}: &mut {described.Rust}");
                before.Append($"        let {value} = crate::rt::value_arg({name});\n");
                after.Append($"        if let Some(value) = crate::rt::value_of::<{described.Rust}>(crate::rt::out_value(outs[{i}])) {{\n            *{name} = value;\n        }}\n");
                continue;
            }
            switch (described.Form)
            {
                case Form.Plain:
                    arguments.Add($"{name}: {described.Rust}");
                    before.Append($"        let {value} = crate::rt::value_arg(&{name});\n");
                    break;
                case Form.Generic:
                    arguments.Add($"{name}: &{described.Rust}");
                    before.Append($"        let {value} = crate::rt::value_arg({name});\n");
                    break;
                case Form.Str:
                    arguments.Add($"{name}: {(nullDefault ? "Option<&str>" : "&str")}");
                    before.Append($"        let {value} = crate::rt::{(nullDefault ? "optional_string_arg" : "string_arg")}({name});\n");
                    break;
                case Form.Items:
                    arguments.Add($"mut {name}: impl crate::rt::Items<{described.Element.Rust}>");
                    before.Append($"        let list_{i} = crate::rt::Items::lend(&{name});\n");
                    before.Append($"        let {value} = crate::rt::Arg::<{described.Rust}>::arg(&list_{i});\n");
                    after.Append($"        crate::rt::Items::give_back(&mut {name}, &list_{i});\n");
                    break;
                case Form.Delegate:
                    arguments.Add($"{name}: impl Fn({string.Join(", ", described.Parameters.Select(CallbackParameter))})"
                        + (described.Result == null ? "" : " -> " + CallbackReturn(described.Result)) + " + 'static");
                    before.Append($"        let {value} = {Callback(described, name)};\n");
                    break;
                default:
                    arguments.Add($"{name}: impl crate::rt::Arg<{described.Rust}>");
                    before.Append($"        let {value} = crate::rt::Arg::<{described.Rust}>::arg({name});\n");
                    break;
            }
        }

        var results = new List<string>();
        var returns = new List<string>();
        if (binding.Operation == Operation.Subscribe)
        {
            results.Add("crate::rt::subscription(value)");
            returns.Add("crate::rt::Subscription");
        }
        else if (binding.Result != null && binding.Result != typeof(void))
        {
            var described = Describe(binding.Result, context);
            var expression = $"crate::rt::value_of::<{described.Rust}>(value)";
            var optional = described.Form is Form.Object or Form.Generic or Form.Delegate;
            if (optional && !binding.Required)
            {
                results.Add(expression);
                returns.Add($"Option<{described.Rust}>");
            }
            else
            {
                results.Add(expression + (binding.Required && optional ? $".expect(\"{binding.Member}\")" : ".unwrap_or_default()"));
                returns.Add(described.Rust);
            }
        }
        results.AddRange(outputs);
        returns.AddRange(outputTypes);

        var bounded = binding.TypeArguments.Select(t => t.Name).ToList();
        var methodGenerics = binding.MethodGenerics.Select(t => t.Name).ToList();
        Doc(body, binding.Doc, $"`{binding.Declaring.Name.Split('`')[0]}.{binding.Member}`.", "    ");
        Alias(body, binding.Name, binding.Member);
        if (binding.Deprecated) body.Append("    #[deprecated]\n");
        body.Append("    pub fn ").Append(binding.Name);
        if (methodGenerics.Count > 0)
            body.Append('<').Append(string.Join(", ", methodGenerics.Select(g => g + ": crate::rt::Value"))).Append('>');
        body.Append('(').Append(string.Join(", ", arguments)).Append(')');
        if (returns.Count == 1) body.Append(" -> ").Append(returns[0]);
        else if (returns.Count > 1) body.Append(" -> (").Append(string.Join(", ", returns)).Append(')');
        body.Append(" {\n").Append(before);
        var types = string.Join(", ", bounded.Concat(methodGenerics).Select(g => $"<{g} as crate::rt::OptionSlot>::TYPE"));
        body.Append($"        let mut outs = [0u32; {values.Count}];\n");
        var spec = $"invoke|global::{Definition(binding.Declaring)}|{binding.Member}|{binding.Signature}|{(int)binding.Operation}";
        Name(spec, $"{context.Rust}::{binding.Name}", binding.Obsolete);
        body.Append("        let value = crate::rt::dynamic(\n");
        body.Append($"            crate::invoke_import!({Quote(spec)}),\n");
        body.Append($"            {(int)binding.Operation},\n");
        body.Append($"            {Quote(Definition(binding.Declaring))},\n");
        body.Append($"            {Quote(binding.Member)},\n");
        body.Append($"            {Quote(binding.Signature)},\n");
        body.Append($"            &[{types}],\n");
        body.Append($"            {(binding.Receiver ? "crate::rt::raw(self)" : "0")},\n");
        body.Append($"            &[{string.Join(", ", values)}],\n");
        body.Append("            &mut outs,\n        );\n");
        body.Append(after);
        if (results.Count == 0) body.Append("        let _ = value;\n");
        else if (results.Count == 1) body.Append("        ").Append(results[0]).Append('\n');
        else body.Append("        (").Append(string.Join(", ", results)).Append(")\n");
        body.Append("    }\n\n");
    }

    private static string Definition(Type type) => (type.IsGenericType ? type.GetGenericTypeDefinition() : type).FullName;

    private static string CallbackParameter(Dyn parameter) =>
        parameter.Present ? parameter.Rust : $"Option<{parameter.Rust}>";

    private static string CallbackReturn(Dyn result) =>
        result.Form is Form.Object or Form.Delegate ? $"Option<{result.Rust}>" : result.Rust;

    private static string Callback(Dyn delegated, string name)
    {
        var text = new StringBuilder($"crate::rt::callback({delegated.Parameters.Count}, move |");
        text.Append(delegated.Parameters.Count > 0 ? "mut arguments" : "_").Append("| {\n");
        var passed = new List<string>();
        for (var i = 0; i < delegated.Parameters.Count; i++)
        {
            var parameter = delegated.Parameters[i];
            var read = $"crate::rt::value_of::<{parameter.Rust}>(arguments[{i}].take())";
            text.Append($"            let x{i} = {read}{(parameter.Present ? ".expect(\"an argument\")" : "")};\n");
            passed.Add("x" + i);
        }
        var call = $"{name}({string.Join(", ", passed)})";
        if (delegated.Result == null) text.Append($"            {call};\n            None\n");
        else if (delegated.Result.Form is Form.Object or Form.Delegate)
            text.Append($"            {call}.as_ref().map(crate::rt::boxed)\n");
        else text.Append($"            Some(crate::rt::boxed(&{call}))\n");
        return text.Append("        })").ToString();
    }

    // ---- Generic methods and members C# mods cannot name ----

    private bool EmitDynamicMethod(TypeDef type, MethodInfo method, StringBuilder body, Namer namer, bool extension, List<MethodInfo> siblings)
    {
        if (Unreturnable(method.ReturnType)) return false;
        var declared = method.GetParameters();
        // Only spans can be built from the values that cross; other stack-only types cannot.
        if (declared.Any(p => Unbuildable(p.ParameterType))) return false;

        // The static class it lives in already counted an extension.
        if (!extension) Count(method.DeclaringType, true);
        // An array overload already serves the same calls.
        if (declared.Any(p => p.ParameterType.IsByRefLike) && siblings != null
            && siblings.Any(other => other != method && SameAsArrays(method, other))) return true;

        var binding = new Late
        {
            Declaring = method.DeclaringType,
            Member = method.Name,
            Signature = Signature(method),
            MethodGenerics = method.IsGenericMethodDefinition ? method.GetGenericArguments() : Type.EmptyTypes,
            Receiver = !method.IsStatic || extension,
            Result = method.ReturnType,
            Doc = type.Docs.Member(method),
            Deprecated = Model.IsDeprecated(method),
            Obsolete = Model.ObsoleteMessage(method),
        };
        var used = new HashSet<string> { "this", "value", "outs" };
        foreach (var info in declared)
        {
            binding.Parameters.Add((Claimed(used, info.Name ?? "value"), info.ParameterType,
                info.ParameterType.IsByRef && info.IsOut && !info.IsIn,
                info.ParameterType.IsByRef && !info.IsOut && !info.IsIn,
                info.HasDefaultValue && !info.ParameterType.IsValueType && !info.ParameterType.IsByRef && info.RawDefaultValue == null));
        }
        var stem = StemOf(type, method);
        if (namer.Taken(stem) && binding.MethodGenerics.Length > 0) stem += "_as";
        var signature = binding.Parameters.Select(p => (p.Name.Trim('_'), Naming.TypeToken(p.Type))).ToList();
        binding.Name = namer.Claim(Keys.Method(method, declared.Length, type.Clr), stem, signature);
        // The receiver of an extension is `self`, but the game still takes it as an argument.
        if (extension) EmitExtension(type, binding, body);
        else EmitDynamic(type, binding, body);
        return true;
    }

    private void EmitExtension(TypeDef type, Late binding, StringBuilder body)
    {
        var receiver = binding.Parameters[0].Name;
        var text = new StringBuilder();
        EmitDynamic(type, binding, text);
        var written = text.ToString();
        var described = Describe(binding.Parameters[0].Type, type);
        written = written.Replace($"&self, {receiver}: impl crate::rt::Arg<{described.Rust}>", "&self")
            .Replace($"let a0 = crate::rt::Arg::<{described.Rust}>::arg({receiver});", "let a0 = crate::rt::value_arg(self);")
            .Replace("crate::rt::raw(self),\n            &[a0", "0,\n            &[a0");
        body.Append(written);
    }

    // Reflection reads a returned reference; a stack-only value or a pointer cannot be boxed.
    private static bool Unreturnable(Type type)
    {
        if (type.IsByRef) type = type.GetElementType();
        return type.IsByRefLike || type.IsPointer;
    }

    private static bool Unbuildable(Type type)
    {
        // Reflection takes an address for a pointer, but hands none back through `ref` or `out`.
        if (type.IsByRef && type.GetElementType().IsPointer) return true;
        if (type.IsByRef) type = type.GetElementType();
        if (type.IsPointer) return type.ContainsGenericParameters;
        if (!type.IsByRefLike) return false;
        if (!type.IsGenericType) return true;
        var open = type.GetGenericTypeDefinition();
        return open != typeof(Span<>) && open != typeof(ReadOnlySpan<>);
    }

    private static bool SameAsArrays(MethodInfo spans, MethodInfo arrays)
    {
        if (spans.Name != arrays.Name) return false;
        var mine = spans.GetParameters();
        var theirs = arrays.GetParameters();
        if (mine.Length != theirs.Length) return false;
        return !theirs.Any(p => p.ParameterType.IsByRefLike) && mine.Zip(theirs).All(pair => Spelled(pair.First.ParameterType) == pair.Second.ParameterType.ToString());

        static string Spelled(Type type) => type.IsByRefLike && type.IsGenericType
            ? type.GetGenericArguments()[0] + "[]"
            : type.ToString();
    }

    private void EmitDynamicField(TypeDef type, FieldInfo field, StringBuilder body, Namer namer)
    {
        Count(field.DeclaringType, true);
        var stem = Naming.Member(field.Name);
        if (namer.Taken(Names.Identifier(stem))) stem += "_field";
        var binding = new Late
        {
            Declaring = field.DeclaringType,
            Member = field.Name,
            Operation = Operation.GetField,
            Receiver = !field.IsStatic,
            Result = field.FieldType,
            Name = namer.Claim(Keys.Get(field, type.Clr), stem),
            Doc = type.Docs.Member(field),
        };
        EmitDynamic(type, binding, body);
        if (field.IsInitOnly || field.IsLiteral) return;
        EmitDynamic(type, new Late
        {
            Declaring = field.DeclaringType,
            Member = field.Name,
            Operation = Operation.SetField,
            Receiver = !field.IsStatic,
            Parameters = new() { ("value_", field.FieldType, false, false, false) },
            Name = namer.Claim(Keys.Set(field, type.Clr), "set_" + stem),
            Doc = type.Docs.Member(field),
        }, body);
    }

    // ---- Generic types ----

    private void EmitWrapper(TypeDef type)
    {
        var text = new StringBuilder();
        code[type] = text;
        var clr = type.Clr;
        var gate = type.Feature == null ? "" : $"#[cfg(feature = \"{type.Feature}\")]\n";
        var parameters = clr.GetGenericArguments();
        var bounded = string.Join(", ", parameters.Select(p => p.Name + ": crate::rt::Value"));
        var names = string.Join(", ", parameters.Select(p => p.Name));
        var parent = type.Base?.Path ?? AnyObject;
        var ancestors = type.Ancestors.Select(a => a.Path).Distinct().ToList();

        Doc(text, type.Docs.Type(clr), $"`{clr.FullName}`.", "");
        text.Append(gate).Append($"pub struct {type.Rust}<{bounded}>(pub(crate) {parent}, ::core::marker::PhantomData<({names},)>);\n\n");
        text.Append(gate).Append($"crate::cs_generic!({type.Rust}<{names}>, {parent}, {Quote(clr.FullName)}, [{string.Join(", ", ancestors)}]);\n\n");

        var body = new StringBuilder();
        var sources = new List<Type> { clr };
        if (clr.IsInterface)
            sources.AddRange(clr.GetInterfaces().Where(i => (i.Namespace ?? "").StartsWith("Vintagestory", StringComparison.Ordinal)));
        for (var current = clr.BaseType; current != null && current.IsGenericType
            && (current.Namespace ?? "").StartsWith("Vintagestory", StringComparison.Ordinal); current = current.BaseType)
            sources.Add(current);
        var namer = new Namer(book, "generic:" + Keys.Scope(clr),
            Keys.Live(sources.Select(s => s.IsGenericType ? s.GetGenericTypeDefinition() : s), clr));

        const BindingFlags Public = BindingFlags.Public | BindingFlags.Instance | BindingFlags.Static | BindingFlags.DeclaredOnly;
        if (!clr.IsAbstract && !clr.IsInterface)
        {
            namer.Allow("new");
            foreach (var constructor in clr.GetConstructors(BindingFlags.Instance | BindingFlags.Public).Where(Model.Usable))
            {
                if (constructor.GetParameters().Any(p => Unbuildable(p.ParameterType) || p.ParameterType.IsByRef))
                {
                    Skip(constructor, "a constructor of a generic type taking a reference or pointer");
                    continue;
                }
                Count(clr, true);
                var used = new HashSet<string> { "value", "outs" };
                var binding = new Late
                {
                    Declaring = clr,
                    Member = ".ctor",
                    Operation = Operation.Construct,
                    Signature = Signature(constructor),
                    TypeArguments = parameters.ToList(),
                    Result = clr.MakeGenericType(parameters),
                    Required = true,
                    Doc = type.Docs.Member(constructor),
                };
                foreach (var info in constructor.GetParameters())
                    binding.Parameters.Add((Claimed(used, info.Name ?? "value"), info.ParameterType, false, false, false));
                binding.Name = namer.Claim(Keys.Method(constructor, binding.Parameters.Count, clr), "new",
                    binding.Parameters.Select(p => (p.Name.Trim('_'), Naming.TypeToken(p.Type))).ToList());
                EmitDynamic(type, binding, body);
            }
        }

        foreach (var source in sources)
        {
            var declaring = source.IsGenericType ? source.GetGenericTypeDefinition() : source;
            foreach (var field in declaring.GetFields(Public).Where(f => !f.IsSpecialName && !f.IsLiteral && Model.Usable(f)).OrderBy(f => f.Name, StringComparer.Ordinal))
            {
                if (declaring.GetEvent(field.Name, Public) != null) continue;
                Count(declaring, true);
                WrapperField(declaring, field.Name, field.IsStatic ? null : "self", field, body, namer, type, parameters, Operation.GetField);
                if (!field.IsInitOnly) WrapperField(declaring, field.Name, field.IsStatic ? null : "self", field, body, namer, type, parameters, Operation.SetField);
            }
            foreach (var handled in declaring.GetEvents(Public).Where(Model.Usable).OrderBy(e => e.Name, StringComparer.Ordinal))
            {
                var add = handled.GetAddMethod();
                if (add == null) continue;
                Count(declaring, true);
                var stem = Naming.Event(handled.DeclaringType, handled.Name);
                EmitDynamic(type, new Late
                {
                    Declaring = declaring,
                    Member = handled.Name,
                    Operation = Operation.Subscribe,
                    TypeArguments = parameters.ToList(),
                    Receiver = !add.IsStatic,
                    Parameters = new() { ("handler", handled.EventHandlerType, false, false, false) },
                    Name = namer.Claim(Keys.Event(handled, clr), stem.StartsWith("on_", StringComparison.Ordinal) ? stem : "on_" + stem),
                    Doc = type.Docs.Member(handled),
                }, body);
            }
            var methods = declaring.GetMethods(Public)
                .Where(m => Model.Usable(m) && !m.Name.Contains('.') && !m.Name.StartsWith("add_", StringComparison.Ordinal)
                    && !m.Name.StartsWith("remove_", StringComparison.Ordinal) && !m.Name.StartsWith("op_", StringComparison.Ordinal)
                    && m.Name != "Finalize")
                .OrderBy(m => m.GetParameters().Length).ThenBy(m => m.ToString(), StringComparer.Ordinal).ToList();
            foreach (var method in methods)
            {
                if (Unreturnable(method.ReturnType) || method.GetParameters().Any(p => Unbuildable(p.ParameterType)))
                {
                    Skip(method, "a member of a generic type taking or returning a reference");
                    continue;
                }
                Count(declaring, true);
                var used = new HashSet<string> { "this", "value", "outs" };
                var binding = new Late
                {
                    Declaring = declaring,
                    Member = method.Name,
                    Signature = Signature(method),
                    TypeArguments = parameters.ToList(),
                    MethodGenerics = method.IsGenericMethodDefinition ? method.GetGenericArguments() : Type.EmptyTypes,
                    Receiver = !method.IsStatic,
                    Result = method.ReturnType,
                    Doc = type.Docs.Member(method),
                };
                foreach (var info in method.GetParameters())
                {
                    binding.Parameters.Add((Claimed(used, info.Name ?? "value"), info.ParameterType,
                        info.ParameterType.IsByRef && info.IsOut && !info.IsIn,
                        info.ParameterType.IsByRef && !info.IsOut && !info.IsIn, false));
                }
                // Properties and indexers read like the rest of the API.
                var stem = !method.IsSpecialName ? StemOf(type, method)
                    : method.Name == "get_Item" ? "get_at"
                    : method.Name == "set_Item" ? "set_at"
                    : method.Name.StartsWith("get_", StringComparison.Ordinal) ? Naming.Member(method.Name[4..])
                    : "set_" + Naming.Member(method.Name[4..]);
                binding.Name = namer.Claim(Keys.Method(method, binding.Parameters.Count, clr), stem,
                    binding.Parameters.Select(p => (p.Name.Trim('_'), Naming.TypeToken(p.Type))).ToList());
                EmitDynamic(type, binding, body);
            }
        }

        if (body.Length > 0)
            text.Append(gate).Append($"impl<{bounded}> {type.Rust}<{names}> {{\n").Append(body).Append("}\n\n");
    }

    private void WrapperField(Type declaring, string name, string receiver, FieldInfo field, StringBuilder body, Namer namer, TypeDef type, Type[] parameters, Operation operation)
    {
        var set = operation == Operation.SetField;
        EmitDynamic(type, new Late
        {
            Declaring = declaring,
            Member = name,
            Operation = operation,
            TypeArguments = parameters.ToList(),
            Receiver = receiver != null,
            Parameters = set ? new() { ("value_", field.FieldType, false, false, false) } : new(),
            Result = set ? null : field.FieldType,
            Name = namer.Claim(set ? Keys.Set(field, type.Clr) : Keys.Get(field, type.Clr), (set ? "set_" : "") + Naming.Member(name)),
            Doc = type.Docs.Member(field),
        }, body);
    }
}
