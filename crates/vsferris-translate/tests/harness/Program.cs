using System;
using System.Globalization;

namespace Harness
{
    internal sealed partial class Guest
    {
        public Guest() => Initialize();
    }

    internal static class Program
    {
        private static void Main(string[] args)
        {
            foreach (var call in args)
            {
                var parts = call.Split(':');
                var guest = new Guest();
                var result = guest.export_run(int.Parse(parts[0]), long.Parse(parts[1], CultureInfo.InvariantCulture));
                Console.WriteLine(result.ToString(CultureInfo.InvariantCulture));
            }
        }
    }
}
