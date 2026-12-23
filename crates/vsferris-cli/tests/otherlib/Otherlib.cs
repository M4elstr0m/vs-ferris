// Stands for another C# mod that a Rust mod builds on.
using System;
using System.Collections.Generic;
using Vintagestory.API.Common;

namespace Otherlib;

public class OtherlibSystem : ModSystem { }

public abstract class Race
{
    public string Code;
    protected Race(string code) => Code = code;
    public abstract int Strength(int level);
    // `UPDATED` is this library after an update of the kind a game has, which `tests/update.rs`
    // expects the tool to cope with and report.
#if UPDATED
    public virtual string Describe(bool loud = false) => Code + " of strength " + Strength(2);
#else
    public virtual string Describe() => Code + " of strength " + Strength(2);
#endif
}

public static class Races
{
    private static readonly List<Race> All = new();
    public static event Action<Race> Registered;

    public static void Register(Race race)
    {
        All.Add(race);
        Registered?.Invoke(race);
    }

#if UPDATED
    [Obsolete("use DescribeEach instead")]
#endif
    public static string DescribeAll() => string.Join(";", All.ConvertAll(r => r.Describe()));

#if UPDATED
    // Fewer parameters would give this one the plain name, were names not recorded.
    public static string Shout() => "!";
#endif
    public static string Shout(string word) => word + "!";

    public static void Fill(float[] values)
    {
        for (var i = 0; i < values.Length; i++) values[i] = i * 2;
    }

    public static float Sum(ReadOnlySpan<float> values)
    {
        var total = 0f;
        foreach (var value in values) total += value;
        return total;
    }

#if UPDATED
    public static void Negate(Span<long> values)
#else
    public static void Negate(Span<int> values)
#endif
    {
        for (var i = 0; i < values.Length; i++) values[i] = -values[i];
    }

    // A generic method taking a pointer, as OpenGL's bindings have.
    public static unsafe int Tally<T>(T[] labels, int* counter)
    {
        *counter += labels.Length;
        return *counter;
    }

#if UPDATED
    [Obsolete("use Deny instead", true)]
#endif
    public static void Refuse() => throw new InvalidOperationException("no more races");
}

public class Button
{
    private readonly Action<int> pressed;
    public Button(Action<int> pressed) => this.pressed = pressed;
    public virtual void Press(int times) => pressed(times);
}

public class Box<T>
{
    public T Value;
    public T Take() => Value;
}

public class NumberBox : Box<int> { }
