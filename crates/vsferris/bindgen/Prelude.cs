// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System.Text.RegularExpressions;

namespace Bindgen;

internal static class Prelude
{
    // The full path of everything a `pub use crate::..;` of the file names.
    public static HashSet<string> Read(string file)
    {
        var paths = new HashSet<string>();
        foreach (Match use in Regex.Matches(File.ReadAllText(file), @"pub use (crate::[\w:]*?)(?:\{([^}]*)\}|(\w+));"))
        {
            var names = use.Groups[2].Success ? use.Groups[2].Value.Split(',') : new[] { use.Groups[3].Value };
            foreach (var name in names.Select(n => n.Trim()).Where(n => n.Length > 0)) paths.Add(use.Groups[1].Value + name);
        }
        return paths;
    }
}
