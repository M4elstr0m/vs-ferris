// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System.Reflection;
using System.Text;
using System.Text.RegularExpressions;
using System.Xml.Linq;

namespace Bindgen;

// The documentation of one bound item: the game's own words, the C# it stands for, where the
// official reference describes it, and an example when one is written.
internal sealed class Docs
{
    private const string Reference = "https://apidocs.vintagestory.at";

    private sealed record Entry(string Summary, string Remarks, string Returns, List<(string Name, string Text)> Arguments);

    private readonly Dictionary<string, Entry> exact = new();
    private readonly Dictionary<string, Entry> named = new();

    // Snippets of `bindgen/examples`, by the C# name of what they show.
    public static readonly Dictionary<string, string> Examples = new();
    public static readonly HashSet<string> Shown = new();

    public static void LoadExamples(string folder)
    {
        foreach (var file in Directory.EnumerateFiles(folder, "*.rs"))
            Examples[Path.GetFileNameWithoutExtension(file)] = File.ReadAllText(file).TrimEnd();
    }

    public Docs(string path)
    {
        if (!File.Exists(path)) return;
        foreach (var member in XDocument.Load(path).Descendants("member"))
        {
            var id = member.Attribute("name")?.Value;
            if (id == null) continue;
            var entry = new Entry(
                Prose(member.Element("summary")),
                Prose(member.Element("remarks")),
                Prose(member.Element("returns")),
                member.Elements("param")
                    .Select(param => (param.Attribute("name")?.Value, Prose(param)))
                    .Where(param => param.Item1 != null && param.Item2.Length > 0)
                    .ToList());
            if (entry.Summary.Length + entry.Remarks.Length + entry.Returns.Length + entry.Arguments.Count == 0) continue;
            exact[id] = entry;
            // Kept for the overloads the game left undocumented.
            named.TryAdd(Unparameterised(id), entry);
        }
    }

    public string Type(Type type) =>
        Compose(Find("T:" + TypeName(type)), $"`{type.FullName}`.", CSharpSyntax.Declaration(type), type, null, TypeName(type));

    public string Member(MemberInfo member)
    {
        member = Open(member);
        var id = Id(member);
        var declaring = member.DeclaringType;
        var name = TypeName(declaring) + "." + member.Name;
        return Compose(Find(id), $"`{declaring.Name.Split('`')[0]}.{member.Name}`.", CSharpSyntax.Declaration(member), declaring, id[2..], name);
    }

    private Entry Find(string id) =>
        exact.GetValueOrDefault(id) ?? named.GetValueOrDefault(Unparameterised(id));

    private static string Compose(Entry entry, string fallback, string declaration, Type type, string uid, string name)
    {
        var text = new StringBuilder();
        text.Append(entry?.Summary is { Length: > 0 } summary ? summary : fallback);
        if (entry?.Remarks is { Length: > 0 } remarks) text.Append("\n\n").Append(remarks);
        if (entry?.Arguments is { Count: > 0 } arguments)
        {
            text.Append("\n\n# Arguments\n");
            foreach (var (argument, description) in arguments)
                text.Append("\n* `").Append(Names.Identifier(Names.Snake(argument))).Append("`: ").Append(description.Replace("\n", " "));
        }
        if (entry?.Returns is { Length: > 0 } returns) text.Append("\n\n# Returns\n\n").Append(returns);
        if (Examples.TryGetValue(name, out var example))
        {
            Shown.Add(name);
            text.Append("\n\n# Examples\n\n```rust,no_run\n").Append(example).Append("\n```");
        }

        text.Append("\n\n# C# equivalent\n\n```csharp\n").Append(declaration).Append("\n```");
        var assembly = type.Assembly.GetName().Name;
        if (assembly == "VintagestoryAPI")
        {
            text.Append("\n\n[Official documentation](").Append(Reference).Append("/api/")
                .Append(TypeName(type).Replace('`', '-')).Append(".html");
            if (uid != null) text.Append('#').Append(Regex.Replace(uid, "[^A-Za-z0-9]", "_"));
            text.Append(')');
        }
        else text.Append("\n\nFrom `").Append(assembly).Append(".dll`, which the official reference does not cover.");
        return text.ToString();
    }

    // The member as its generic type declares it, which is how the XML names it.
    private static MemberInfo Open(MemberInfo member) =>
        member.DeclaringType.IsConstructedGenericType
            ? member.DeclaringType.GetGenericTypeDefinition()
                .GetMember(member.Name, BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.Static)
                .First(open => open.MetadataToken == member.MetadataToken)
            : member;

    private static string TypeName(Type type)
    {
        if (type.IsConstructedGenericType) type = type.GetGenericTypeDefinition();
        return (type.FullName ?? type.Name).Replace('+', '.');
    }

    private static string Id(MemberInfo member)
    {
        var owner = TypeName(member.DeclaringType) + ".";
        switch (member)
        {
            case MethodBase method:
                var id = new StringBuilder("M:").Append(owner).Append(method is ConstructorInfo ? "#ctor" : method.Name);
                if (method.IsGenericMethod) id.Append("``").Append(method.GetGenericArguments().Length);
                var parameters = method.GetParameters();
                if (parameters.Length > 0)
                    id.Append('(').Append(string.Join(",", parameters.Select(p => Parameter(p.ParameterType)))).Append(')');
                if (method.Name is "op_Implicit" or "op_Explicit") id.Append('~').Append(Parameter(((MethodInfo)method).ReturnType));
                return id.ToString();
            case PropertyInfo: return "P:" + owner + member.Name;
            case FieldInfo: return "F:" + owner + member.Name;
            case EventInfo: return "E:" + owner + member.Name;
            default: return "T:" + TypeName((Type)member);
        }
    }

    private static string Parameter(Type type)
    {
        if (type.IsByRef) return Parameter(type.GetElementType()) + "@";
        if (type.IsPointer) return Parameter(type.GetElementType()) + "*";
        if (type.IsArray)
        {
            var rank = type.GetArrayRank();
            return Parameter(type.GetElementType()) + (rank == 1 ? "[]" : "[" + string.Join(",", Enumerable.Repeat("0:", rank)) + "]");
        }
        if (type.IsGenericParameter) return (type.DeclaringMethod != null ? "``" : "`") + type.GenericParameterPosition;
        if (!type.IsGenericType) return TypeName(type);
        var name = Regex.Replace(TypeName(type), "`\\d+", "");
        return name + "{" + string.Join(",", type.GetGenericArguments().Select(Parameter)) + "}";
    }

    private static string Unparameterised(string id)
    {
        var paren = id.IndexOf('(');
        if (paren >= 0) id = id[..paren];
        return Regex.Replace(id, "``\\d+$", "");
    }

    // XML documentation as Markdown that rustdoc reads as text: nothing in it may look like a
    // link, an HTML tag or an indented code block, which would be compiled as a test.
    private static string Prose(XElement element)
    {
        if (element == null) return "";
        var text = new StringBuilder();
        Write(element, text);
        var lines = text.ToString().Split('\n').Select(line => line.Trim());
        return Regex.Replace(string.Join("\n", lines), "\n{3,}", "\n\n").Trim();
    }

    private static void Write(XElement element, StringBuilder text)
    {
        foreach (var node in element.Nodes())
        {
            if (node is XText plain) text.Append(Escape(plain.Value));
            if (node is not XElement child) continue;
            var reference = child.Attribute("cref")?.Value ?? child.Attribute("name")?.Value ?? child.Attribute("langword")?.Value;
            switch (child.Name.LocalName)
            {
                case "code":
                    text.Append("\n\n```csharp\n").Append(child.Value.Trim()).Append("\n```\n\n");
                    break;
                case "c":
                    text.Append('`').Append(child.Value.Trim()).Append('`');
                    break;
                case "para":
                    text.Append("\n\n");
                    Write(child, text);
                    text.Append("\n\n");
                    break;
                default:
                    if (reference == null) { Write(child, text); break; }
                    var bare = Unparameterised(reference);
                    bare = bare[(bare.IndexOf(':') + 1)..];
                    text.Append('`').Append(bare[(bare.LastIndexOf('.') + 1)..].Split('`')[0]).Append('`');
                    break;
            }
        }
    }

    private static string Escape(string text) => Regex.Replace(text, @"[\[\]<>*_`\\#|]", "\\$0");
}
