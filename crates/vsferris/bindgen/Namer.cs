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

    public static bool IsReserved(string name) => Array.IndexOf(Reserved, name) >= 0;

    private readonly HashSet<string> used = new(Reserved);
    private readonly Dictionary<string, List<(string Name, string Type)>> primaries = new();
    private readonly NameBook book;
    private readonly string scope;
    // Recorded names by signature, and which signature each name waits for.
    private readonly Dictionary<string, string> known = new();
    private readonly Dictionary<string, string> held = new();
    private readonly HashSet<string> claimed = new();

    // `live` are the signatures that still exist: a name waits for one of them, never for a
    // signature that is gone, so what replaces it can take over.
    public Namer(NameBook book, string scope, IReadOnlySet<string> live = null)
    {
        this.book = book;
        this.scope = scope;
        Hold(book.Scope(scope), live);
    }

    private Namer(Namer other, string scope, IReadOnlySet<string> live)
        : this(other.book, scope, live)
    {
        used = new HashSet<string>(other.used);
        primaries = new Dictionary<string, List<(string, string)>>(other.primaries);
    }

    // A class starts from the names its parent has taken.
    public Namer Copy(string scope, IReadOnlySet<string> live) => new(this, scope, live);

    // A parent leaves to its descendants the names they already have.
    public void Hold(IReadOnlyDictionary<string, string> recorded, IReadOnlySet<string> live = null)
    {
        foreach (var (key, name) in recorded)
        {
            if (live != null && !live.Contains(key)) continue;
            if (!held.ContainsKey(name) && known.TryAdd(key, name)) held[name] = key;
        }
    }

    public void Allow(string name) => used.Remove(name);
    public bool Taken(string name) => used.Contains(name) || held.ContainsKey(name);

    public string Claim(string key, string name, IReadOnlyList<(string Name, string Type)> parameters = null) =>
        Named(key, name, parameters, () => Choose(name, parameters));

    public string ClaimFull(string key, string stem, string shortName, IReadOnlyList<(string Name, string Type)> parameters,
        IReadOnlyList<(string Name, string Type)> optional)
    {
        // Named after its short form, so the two read as a pair: `at_by_name` and `at_by_name_and_yaw`.
        var wanted = shortName == stem ? stem + "_with"
            : shortName + "_and_" + string.Join("_", Naming.Coordinates(optional.Select(p => p.Name).ToList()).Take(2));
        return Named(key, wanted, parameters, () => Take(wanted) ? wanted : Choose(stem + "_with", parameters));
    }

    private string Named(string key, string wanted, IReadOnlyList<(string Name, string Type)> parameters, Func<string> choose)
    {
        // Two members with one signature, such as a hiding `new` one, are told apart by order.
        var unique = key;
        for (var index = 2; !claimed.Add(unique); index++) unique = key + "#" + index;
        key = unique;
        string chosen;
        if (known.TryGetValue(key, out var recorded) && used.Add(recorded))
        {
            chosen = recorded;
            if (chosen == wanted && parameters != null) primaries.TryAdd(wanted, parameters.ToList());
        }
        else chosen = choose();
        book.Record(scope, key, chosen);
        return chosen;
    }

    private bool Take(string name) => !held.ContainsKey(name) && used.Add(name);

    private string Choose(string name, IReadOnlyList<(string Name, string Type)> parameters)
    {
        parameters ??= Array.Empty<(string, string)>();
        var candidate = Names.Identifier(name);
        if (Take(candidate))
        {
            primaries[name] = parameters.ToList();
            return candidate;
        }

        var primary = primaries.GetValueOrDefault(name) ?? new();
        var lookup = name.StartsWith("get", StringComparison.Ordinal) || name.StartsWith("find", StringComparison.Ordinal)
            || name.StartsWith("remove", StringComparison.Ordinal) || name.StartsWith("has", StringComparison.Ordinal)
            || name.StartsWith("try", StringComparison.Ordinal);
        var added = parameters.Where(p => primary.All(q => q.Name != p.Name)).Select(p => p.Name).ToList();
        var joint = lookup || parameters.Count <= primary.Count ? "_by_" : "_with_";
        // Two words say which overload it is; a third only when two are not enough.
        var extra = Naming.Coordinates(added);
        // `play_sound_at_player`, not `play_sound_at_by_at_player`.
        if (extra.Count > 0 && extra[0].Split('_') is [var first, _, ..] && first is "at" or "by" or "for" or "from" or "to" or "on" or "in")
        {
            var stem = name.EndsWith("_" + first, StringComparison.Ordinal) ? name[..^(first.Length + 1)] : name;
            var worded = stem + "_" + extra[0];
            if (Take(worded)) return worded;
        }
        for (var words = 2; words <= 3; words++)
        {
            if (extra.Count > 0 && Take(name + joint + string.Join("_", extra.Take(words))))
                return name + joint + string.Join("_", extra.Take(words));
        }

        var changed = parameters.Where((p, i) => i >= primary.Count || primary[i].Type != p.Type).Select(p => p.Type).Distinct().Take(3).ToList();
        if (changed.Count > 0 && Take(name + "_" + string.Join("_", changed)))
            return name + "_" + string.Join("_", changed);

        var all = parameters.Select(p => p.Type).ToList();
        if (all.Count is > 0 and <= 3 && Take(name + "_" + string.Join("_", all)))
            return name + "_" + string.Join("_", all);

        for (var index = 2; ; index++)
        {
            if (Take(name + "_" + index)) return name + "_" + index;
        }
    }
}
