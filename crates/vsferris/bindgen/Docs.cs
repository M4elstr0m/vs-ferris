// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System.Reflection;
using System.Text;
using System.Text.RegularExpressions;
using System.Xml.Linq;

namespace Bindgen;

// Carries the game's XML documentation into rustdoc, so the generated reference reads like the C# one.
internal sealed class Docs
{
    private readonly Dictionary<string, string> summaries = new();

    public Docs(string path)
    {
        if (!File.Exists(path)) return;
        foreach (var member in XDocument.Load(path).Descendants("member"))
        {
            var name = member.Attribute("name")?.Value;
            var summary = member.Element("summary");
            if (name == null || summary == null) continue;
            var text = Flatten(summary).Trim();
            if (text.Length > 0) summaries[Key(name)] = text;
        }
    }

    public string Type(Type type) => summaries.GetValueOrDefault("T:" + TypeName(type));

    public string Member(MemberInfo member)
    {
        var kind = member switch
        {
            MethodBase => "M:",
            PropertyInfo => "P:",
            FieldInfo => "F:",
            EventInfo => "E:",
            _ => "T:",
        };
        var name = member is ConstructorInfo ? "#ctor" : member.Name;
        return summaries.GetValueOrDefault(kind + TypeName(member.DeclaringType) + "." + name);
    }

    private static string TypeName(Type type) => (type.FullName ?? type.Name).Replace('+', '.');

    // Overloads share one entry: the parameter list is dropped.
    private static string Key(string name)
    {
        var paren = name.IndexOf('(');
        if (paren >= 0) name = name[..paren];
        return Regex.Replace(name, "``\\d+$", "");
    }

    private static string Flatten(XElement element)
    {
        var text = new StringBuilder();
        foreach (var node in element.Nodes())
        {
            if (node is XText plain) text.Append(plain.Value);
            else if (node is XElement child)
            {
                var reference = child.Attribute("cref")?.Value ?? child.Attribute("name")?.Value;
                if (reference != null)
                {
                    var bare = Key(reference);
                    bare = bare[(bare.IndexOf(':') + 1)..];
                    text.Append('`').Append(bare[(bare.LastIndexOf('.') + 1)..]).Append('`');
                }
                else text.Append(Flatten(child));
            }
        }
        return Regex.Replace(text.ToString(), "[ \\t]*\\n[ \\t]*", "\n");
    }
}
