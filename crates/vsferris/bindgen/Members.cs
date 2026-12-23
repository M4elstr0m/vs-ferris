// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System.Reflection;
using System.Text;

namespace Bindgen;

// `members.txt`: every import and export a mod could contain, with the Rust name that leads to it,
// and what the game marks obsolete. The tool compares a mod's last build against it.
internal sealed partial class Emitter
{
    private readonly SortedDictionary<string, (string Rust, string Obsolete)> members = new(StringComparer.Ordinal);

    private void Name(string spec, string rust, string obsolete = null) => members[spec] = (rust, obsolete);

    private void WriteMembers()
    {
        var version = model.Exported.First(t => t.FullName == "Vintagestory.API.Config.GameVersion")
            .GetField("ShortGameVersion").GetValue(null);
        var text = new StringBuilder("@\t").Append(version).Append('\n');
        foreach (var (spec, (rust, obsolete)) in members)
            text.Append(spec).Append('\t').Append(rust).Append('\t').Append(obsolete).Append('\n');
        foreach (var type in model.Exported.OrderBy(t => t.FullName, StringComparer.Ordinal))
        {
            Obsoletes(text, type, "", type);
            foreach (var member in type.GetMembers(Model.Declared)) Obsoletes(text, type, member.Name, member);
        }
        File.WriteAllText(Path.Combine(output, "members.txt"), text.ToString());
    }

    // Also what is obsolete as an error: it has no binding, and its message says what replaced it.
    private static void Obsoletes(StringBuilder text, Type type, string member, MemberInfo of)
    {
        if (Model.ObsoleteMessage(of) is { } message)
            text.Append("!\t").Append(Names.CSharp(type)).Append('\t').Append(member).Append('\t').Append(message).Append('\n');
    }
}
