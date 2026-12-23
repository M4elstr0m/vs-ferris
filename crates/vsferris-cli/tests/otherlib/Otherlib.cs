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
    public virtual string Describe() => Code + " of strength " + Strength(2);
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

    public static string DescribeAll() => string.Join(";", All.ConvertAll(r => r.Describe()));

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

    public static void Negate(Span<int> values)
    {
        for (var i = 0; i < values.Length; i++) values[i] = -values[i];
    }

    // A generic method taking a pointer, as OpenGL's bindings have.
    public static unsafe int Tally<T>(T[] labels, int* counter)
    {
        *counter += labels.Length;
        return *counter;
    }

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
