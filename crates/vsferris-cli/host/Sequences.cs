// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System;
using System.Collections;
using System.Collections.Concurrent;
using System.Collections.Generic;

namespace VsFerrisMod;

// The game mixes the old and generic collection interfaces; these bridge them.
internal static class Sequences
{
    public interface IOperations
    {
        int Count(object target);
        bool Add(object target, object value);
        bool Remove(object target, object value);
    }

    private sealed class Operations<T> : IOperations
    {
        public int Count(object target) => target switch
        {
            ICollection<T> collection => collection.Count,
            IReadOnlyCollection<T> collection => collection.Count,
            _ => System.Linq.Enumerable.Count((IEnumerable<T>)target),
        };

        public bool Add(object target, object value)
        {
            switch (target)
            {
                case ISet<T> set: return set.Add((T)value);
                case ICollection<T> collection: collection.Add((T)value); return true;
                case Queue<T> queue: queue.Enqueue((T)value); return true;
                default: throw new NotSupportedException($"cannot add to a {target.GetType()}");
            }
        }

        public bool Remove(object target, object value) => ((ICollection<T>)target).Remove((T)value);
    }

    private static readonly ConcurrentDictionary<Type, IOperations> ByElement = new();

    private static IOperations For(Type element) =>
        ByElement.GetOrAdd(element, type => (IOperations)Activator.CreateInstance(typeof(Operations<>).MakeGenericType(type)));

    public static int Count(object target) => target switch
    {
        ICollection collection => collection.Count,
        _ => Vsf.ElementType(target.GetType()) is { } element ? For(element).Count(target) : Slow(target),
    };

    private static int Slow(object target)
    {
        var count = 0;
        foreach (var _ in (IEnumerable)target) count++;
        return count;
    }

    public static object At(object target, int index)
    {
        if (target is IList list) return index < list.Count ? list[index] : null;
        foreach (var item in (IEnumerable)target)
        {
            if (index-- == 0) return item;
        }
        return null;
    }

    public static bool Add(object target, Type element, object value)
    {
        if (target is IList list)
        {
            list.Add(value);
            return true;
        }
        return For(element).Add(target, value);
    }

    public static bool Remove(object target, Type element, object value)
    {
        if (target is IList list)
        {
            var index = list.IndexOf(value);
            if (index < 0) return false;
            list.RemoveAt(index);
            return true;
        }
        return For(element).Remove(target, value);
    }

    public static bool Contains(object target, object value)
    {
        if (target is IList list) return list.Contains(value);
        foreach (var item in (IEnumerable)target)
        {
            if (Equals(item, value)) return true;
        }
        return false;
    }

    public interface ITable
    {
        Type KeyType { get; }
        Type ValueType { get; }
        bool TryGet(object key, out object value);
        void Set(object key, object value);
        bool Remove(object key);
        object Keys();
        object Values();
    }

    private sealed class Generic<TKey, TValue> : ITable
    {
        private readonly object target;

        public Generic(object target) => this.target = target;

        public Type KeyType => typeof(TKey);
        public Type ValueType => typeof(TValue);

        public bool TryGet(object key, out object value)
        {
            TValue found = default;
            var present = target switch
            {
                IDictionary<TKey, TValue> map => map.TryGetValue((TKey)key, out found),
                IReadOnlyDictionary<TKey, TValue> map => map.TryGetValue((TKey)key, out found),
                _ => false,
            };
            value = present ? found : null;
            return present;
        }

        public void Set(object key, object value) => ((IDictionary<TKey, TValue>)target)[(TKey)key] = (TValue)value;

        public bool Remove(object key) => ((IDictionary<TKey, TValue>)target).Remove((TKey)key);

        public object Keys() => new List<TKey>(System.Linq.Enumerable.Select((IEnumerable<KeyValuePair<TKey, TValue>>)target, e => e.Key));

        public object Values() => new List<TValue>(System.Linq.Enumerable.Select((IEnumerable<KeyValuePair<TKey, TValue>>)target, e => e.Value));
    }

    private sealed class Untyped : ITable
    {
        private readonly IDictionary map;

        public Untyped(IDictionary map) => this.map = map;

        public Type KeyType => typeof(object);
        public Type ValueType => typeof(object);

        public bool TryGet(object key, out object value)
        {
            value = map[key];
            return map.Contains(key);
        }

        public void Set(object key, object value) => map[key] = value;

        public bool Remove(object key)
        {
            var present = map.Contains(key);
            map.Remove(key);
            return present;
        }

        public object Keys() => new List<object>(System.Linq.Enumerable.Cast<object>(map.Keys));

        public object Values() => new List<object>(System.Linq.Enumerable.Cast<object>(map.Values));
    }

    public static ITable Table(object target)
    {
        var arguments = Vsf.DictionaryArguments(target.GetType())
            ?? Vsf.Find(target.GetType(), typeof(IReadOnlyDictionary<,>))?.GetGenericArguments();
        if (arguments == null) return new Untyped((IDictionary)target);
        return (ITable)Activator.CreateInstance(typeof(Generic<,>).MakeGenericType(arguments), target);
    }
}
