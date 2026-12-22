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

AssemblyLoadContext.Default.Resolving += (context, name) =>
{
    foreach (var folder in new[] { game, Path.Combine(game, "Lib"), Path.Combine(game, "Mods") })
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

var defined = targets
    .SelectMany(t => AssemblyLoadContext.Default.LoadFromAssemblyPath(Path.Combine(game, t.Path)).GetExportedTypes())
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
model.AddExternal();
model.Resolve();

new Emitter(model, output).Run();
return 0;
