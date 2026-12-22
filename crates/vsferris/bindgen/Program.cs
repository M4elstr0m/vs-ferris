// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System.Reflection;
using System.Runtime.Loader;
using Bindgen;

if (args.Length != 2)
{
    Console.Error.WriteLine("usage: bindgen <game folder> <output folder>");
    return 2;
}

var game = Path.GetFullPath(args[0]);
var output = Path.GetFullPath(args[1]);
Directory.CreateDirectory(output);

var libraries = Environment.GetEnvironmentVariable("VSFERRIS_BIND") is { Length: > 0 } bind
    ? Libraries.Find(Path.GetFullPath(bind), Path.Combine(output, "libraries"))
    : new List<string>();

AssemblyLoadContext.Default.Resolving += (context, name) =>
{
    var folders = new[] { game, Path.Combine(game, "Lib"), Path.Combine(game, "Mods") }
        .Concat(libraries.Select(Path.GetDirectoryName));
    foreach (var folder in folders)
    {
        var path = Path.Combine(folder, name.Name + ".dll");
        if (File.Exists(path)) return context.LoadFromAssemblyPath(path);
    }
    return null;
};

// The feature is the cargo feature that gates the assembly's bindings; null means always present.
var targets = new (string Path, string Feature)[]
{
    ("VintagestoryAPI.dll", null),
    ("Lib/cairo-sharp.dll", null),
    ("Mods/VSEssentials.dll", "essentials"),
    ("Mods/VSSurvivalMod.dll", "survival"),
    ("Mods/VSCreativeMod.dll", "creative"),
    ("VintagestoryLib.dll", "engine"),
};

var defined = targets.Select(t => Path.Combine(game, t.Path)).Concat(libraries)
    .SelectMany(path => AssemblyLoadContext.Default.LoadFromAssemblyPath(path).GetExportedTypes())
    .Where(t => t.DeclaringType == null)
    .GroupBy(t => t.FullName);
Names.Ambiguous.UnionWith(defined.Where(g => g.Count() > 1).Select(g => g.Key));

var model = new Model();
foreach (var (relative, feature) in targets)
{
    var path = Path.Combine(game, relative);
    var assembly = AssemblyLoadContext.Default.LoadFromAssemblyPath(path);
    model.AddAssembly(assembly, feature, new Docs(Path.ChangeExtension(path, ".xml")));
}
foreach (var path in libraries)
{
    var assembly = AssemblyLoadContext.Default.LoadFromAssemblyPath(path);
    // Behind the default features, so that they see every type of the game.
    model.AddAssembly(assembly, "creative", new Docs(Path.ChangeExtension(path, ".xml")),
        new[] { "mods", Names.Identifier(Names.Snake(assembly.GetName().Name)) });
}
model.AddExternal();
model.Resolve();

new Emitter(model, output) { Libraries = libraries }.Run();
return 0;
