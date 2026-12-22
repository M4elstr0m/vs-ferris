// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System.IO.Compression;

namespace Bindgen;

// Other mods' code a mod wants typed bindings for: every DLL in a folder, those inside mod zips
// included.
internal static class Libraries
{
    public static List<string> Find(string folder, string unpacked)
    {
        if (!Directory.Exists(folder)) return new();
        if (Directory.Exists(unpacked)) Directory.Delete(unpacked, true);
        var found = Directory.GetFiles(folder, "*.dll").ToList();
        foreach (var zip in Directory.GetFiles(folder, "*.zip").OrderBy(p => p, StringComparer.Ordinal))
        {
            var target = Path.Combine(unpacked, Path.GetFileNameWithoutExtension(zip));
            using var archive = ZipFile.OpenRead(zip);
            foreach (var entry in archive.Entries.Where(e => e.Name.EndsWith(".dll", StringComparison.OrdinalIgnoreCase)))
            {
                Directory.CreateDirectory(target);
                var path = Path.Combine(target, entry.Name);
                entry.ExtractToFile(path, true);
                found.Add(path);
            }
        }
        return found.Select(Path.GetFullPath).OrderBy(p => p, StringComparer.Ordinal).ToList();
    }
}
