// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System.Text;

namespace Bindgen;

// The Rust names that C# signatures already have, so that a game update cannot move one to another.
internal sealed class NameBook
{
    private readonly SortedDictionary<string, SortedDictionary<string, string>> scopes = new(StringComparer.Ordinal);

    public static NameBook Load(string path)
    {
        var book = new NameBook();
        if (!File.Exists(path)) return book;
        var scope = "";
        foreach (var line in File.ReadLines(path))
        {
            if (line.Length == 0 || line[0] == '#') continue;
            if (line[0] == '[') scope = line[1..^1];
            else
            {
                var space = line.IndexOf(' ');
                book.Record(scope, line[(space + 1)..], line[..space]);
            }
        }
        return book;
    }

    public IReadOnlyDictionary<string, string> Scope(string scope) =>
        scopes.TryGetValue(scope, out var names) ? names : new SortedDictionary<string, string>();

    public void Record(string scope, string key, string name)
    {
        if (!scopes.TryGetValue(scope, out var names)) scopes[scope] = names = new(StringComparer.Ordinal);
        names[key] = name;
    }

    public void Save(string path)
    {
        var text = new StringBuilder("# The Rust name of each C# signature. Written by `just names`; edit only to choose a better name (ADR 0055).\n");
        foreach (var (scope, names) in scopes)
        {
            text.Append('[').Append(scope).Append("]\n");
            foreach (var (key, name) in names) text.Append(name).Append(' ').Append(key).Append('\n');
        }
        File.WriteAllText(path, text.ToString());
    }
}
