// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System;
using System.Collections;
using System.Collections.Generic;

namespace VsFerrisMod;

// Uses the game's collections in place, whatever concrete type they are.
internal sealed partial class GuestModule
{
    private int rt_new_collection(int kind, int key, int keyLength, int value, int valueLength)
    {
        var element = Vsf.CodeType(Vsf.Literal(value, valueLength));
        var type = kind switch
        {
            0 => typeof(List<>).MakeGenericType(element),
            1 => typeof(Dictionary<,>).MakeGenericType(Vsf.CodeType(Vsf.Literal(key, keyLength)), element),
            _ => typeof(HashSet<>).MakeGenericType(element),
        };
        return Vsf.Add(Activator.CreateInstance(type));
    }

    private int rt_len(int collection) => Sequences.Count(Vsf.Get(collection));

    private void rt_clear(int collection)
    {
        var target = Vsf.Get(collection);
        switch (target)
        {
            case IList list when !list.IsFixedSize: list.Clear(); return;
            case IList list: System.Array.Clear((System.Array)list); return;
            case IDictionary map: map.Clear(); return;
            default: target.GetType().GetMethod("Clear", Type.EmptyTypes).Invoke(target, null); return;
        }
    }

    private void rt_list_get(int list, int index, int code, int length, int slots) =>
        Vsf.WriteOptional(Vsf.Literal(code, length), slots, Sequences.At(Vsf.Get(list), index));

    private const int WidestElement = 5 * 8;

    private void rt_list_read(int list, int start, int count, int code, int length, int slots)
    {
        var target = Vsf.Get(list);
        var description = Vsf.Literal(code, length);
        if (target is IList items)
        {
            var end = Math.Min(start + count, items.Count);
            for (var i = start; i < end; i++)
                Vsf.WriteOptional(description, slots + (i - start) * WidestElement, items[i]);
            return;
        }
        var index = 0;
        foreach (var item in (IEnumerable)target)
        {
            if (index >= start) Vsf.WriteOptional(description, slots + (index - start) * WidestElement, item);
            if (++index == start + count) return;
        }
    }

    private int rt_list_write(int list, int operation, int index, int code, int length, int slots)
    {
        var target = Vsf.Get(list);
        var description = Vsf.Literal(code, length);
        var element = Vsf.ElementType(target.GetType()) ?? typeof(object);
        object Value() => Vsf.Convert(Vsf.ReadOptional(description, slots), element);

        switch (operation)
        {
            case 0:
                ((IList)target)[index] = Value();
                return 1;
            case 1:
                if (index < 0) Sequences.Add(target, element, Value());
                else ((IList)target).Insert(index, Value());
                return 1;
            case 2:
                ((IList)target).RemoveAt(index);
                return 1;
            case 3:
                return Sequences.Remove(target, element, Value()) ? 1 : 0;
            case 4:
                return Sequences.Contains(target, Value()) ? 1 : 0;
            default:
                return Sequences.Add(target, element, Value()) ? 1 : 0;
        }
    }

    private int rt_map_entry(int map, int operation, int keyCode, int keyLength, int key, int valueCode, int valueLength, int value)
    {
        var target = Vsf.Get(map);
        var table = Sequences.Table(target);
        var keyDescription = Vsf.Literal(keyCode, keyLength);
        var wanted = Vsf.Convert(Vsf.ReadOptional(keyDescription, key), table.KeyType);
        switch (operation)
        {
            case 0:
                if (!table.TryGet(wanted, out var found) || found == null) return 0;
                Vsf.WriteOptional(Vsf.Literal(valueCode, valueLength), value, found);
                return 1;
            case 1:
                return table.TryGet(wanted, out _) ? 1 : 0;
            case 2:
                table.Set(wanted, Vsf.Convert(Vsf.ReadOptional(Vsf.Literal(valueCode, valueLength), value), table.ValueType));
                return 1;
            default:
                return table.Remove(wanted) ? 1 : 0;
        }
    }

    private int rt_map_part(int map, int values)
    {
        var table = Sequences.Table(Vsf.Get(map));
        return Vsf.Add(values != 0 ? table.Values() : table.Keys());
    }
}
