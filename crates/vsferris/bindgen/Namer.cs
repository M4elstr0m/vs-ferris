// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

namespace Bindgen;

// Rust has no overloading, so each C# overload needs its own predictable name.
internal sealed class Namer
{
    private static readonly string[] Reserved =
    {
        "clone", "clone_from", "eq", "ne", "hash", "fmt", "drop", "deref", "base", "cast", "upcast", "is",
        "from_object", "as_object", "into_object", "borrow", "borrow_mut", "to_owned", "into", "from",
        "type_id", "try_into", "try_from", "cs_type_name", "call_dynamic", "get_dynamic", "set_dynamic",
        "new", "instantiate", "arg",
    };

    private readonly HashSet<string> used = new(Reserved);
    private readonly Dictionary<string, List<(string Name, string Type)>> primaries = new();

    public Namer()
    {
    }

    private Namer(Namer other)
    {
        used = new HashSet<string>(other.used);
        primaries = new Dictionary<string, List<(string Name, string Type)>>(other.primaries);
    }

    public Namer Copy() => new(this);

    public void Allow(string name) => used.Remove(name);

    public bool Taken(string name) => used.Contains(name);

    // The form of an overload that spells out its optional arguments is named after the short one.
    public string ClaimFull(string stem, string shortName, IReadOnlyList<(string Name, string Type)> parameters,
        IReadOnlyList<(string Name, string Type)> optional)
    {
        var wanted = shortName == stem
            ? stem + "_with"
            : shortName + "_and_" + string.Join("_", optional.Take(3).Select(p => p.Name));
        return used.Add(wanted) ? wanted : Claim(stem + "_with", parameters);
    }

    public string Claim(string name, IReadOnlyList<(string Name, string Type)> parameters = null)
    {
        parameters ??= Array.Empty<(string, string)>();
        var candidate = Names.Identifier(name);
        if (used.Add(candidate))
        {
            primaries[name] = parameters.ToList();
            return candidate;
        }

        var primary = primaries.GetValueOrDefault(name) ?? new();
        var lookup = name.StartsWith("get", StringComparison.Ordinal) || name.StartsWith("find", StringComparison.Ordinal)
            || name.StartsWith("remove", StringComparison.Ordinal) || name.StartsWith("has", StringComparison.Ordinal)
            || name.StartsWith("try", StringComparison.Ordinal);
        var extra = parameters.Where(p => primary.All(q => q.Name != p.Name)).Select(p => p.Name).Take(3).ToList();
        var joint = lookup || parameters.Count <= primary.Count ? "_by_" : "_with_";
        if (extra.Count > 0 && used.Add(name + joint + string.Join("_", extra)))
            return name + joint + string.Join("_", extra);

        var changed = parameters.Where((p, i) => i >= primary.Count || primary[i].Type != p.Type).Select(p => p.Type).Take(3).ToList();
        if (changed.Count > 0 && used.Add(name + "_of_" + string.Join("_", changed)))
            return name + "_of_" + string.Join("_", changed);

        for (var index = 2; ; index++)
        {
            if (used.Add(name + "_" + index)) return name + "_" + index;
        }
    }
}
