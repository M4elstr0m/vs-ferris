// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

using System;
using System.Buffers.Binary;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using System.Text;
using System.Threading;

namespace VsFerrisMod;

// The WASI calls Rust's standard library makes: files, clocks, randomness and printing behave as
// they do for a C# mod. Threads and sockets are not part of them.
internal sealed partial class GuestModule
{
    private const int Success = 0, BadDescriptor = 8, Exists = 20, Invalid = 28, IoError = 29, IsDirectory = 31,
        NotFound = 44, NotDirectory = 54, NotEmpty = 55, NotSupported = 58, NotPermitted = 63;

    private sealed class Descriptor
    {
        public string Path;
        public FileStream Stream;
        public bool Append;
        public string[] Listing;
    }

    // Numbers 0 to 2 are the console and 3 is the root of the file system.
    private readonly List<Descriptor> descriptors = new() { new(), new(), new(), new() { Path = "/" } };
    private readonly MemoryStream[] console = { new(), new() };

    private Span<byte> At(int address, int length) => memory.AsSpan(address, length);
    private void WriteInt(int address, int value) => BinaryPrimitives.WriteInt32LittleEndian(At(address, 4), value);
    private void WriteLong(int address, long value) => BinaryPrimitives.WriteInt64LittleEndian(At(address, 8), value);
    private int ReadInt(int address) => BinaryPrimitives.ReadInt32LittleEndian(At(address, 4));
    private string Text(int address, int length) => Encoding.UTF8.GetString(At(address, length));

    private Descriptor Open(int fd) =>
        fd >= 0 && fd < descriptors.Count && descriptors[fd] != null ? descriptors[fd] : throw new WasiError(BadDescriptor);

    private FileStream File(int fd) => Open(fd).Stream ?? throw new WasiError(IsDirectory);

    private string PathOf(int directory, int path, int length) =>
        System.IO.Path.GetFullPath(System.IO.Path.Combine(Open(directory).Path, Text(path, length)));

    private sealed class WasiError : Exception
    {
        public readonly int Number;
        public WasiError(int number) => Number = number;
    }

    private static int Attempt(Action action)
    {
        try
        {
            action();
            return Success;
        }
        catch (Exception exception)
        {
            return exception switch
            {
                WasiError error => error.Number,
                FileNotFoundException or DirectoryNotFoundException => NotFound,
                UnauthorizedAccessException => NotPermitted,
                ArgumentException => Invalid,
                _ => IoError,
            };
        }
    }

    // ---- Process ----

    private int wasi_snapshot_preview1_args_sizes_get(int count, int size)
    {
        WriteInt(count, 0);
        WriteInt(size, 0);
        return Success;
    }

    private int wasi_snapshot_preview1_args_get(int arguments, int buffer) => Success;

    private static byte[][] Environment()
    {
        var variables = new SortedDictionary<string, string>(StringComparer.Ordinal);
        foreach (DictionaryEntry entry in System.Environment.GetEnvironmentVariables())
            variables[(string)entry.Key] = (string)entry.Value;
        // Rust starts where C# would resolve a relative path.
        variables["PWD"] = Directory.GetCurrentDirectory();
        return variables.Select(v => Encoding.UTF8.GetBytes(v.Key + "=" + v.Value + "\0")).ToArray();
    }

    private int wasi_snapshot_preview1_environ_sizes_get(int count, int size)
    {
        var variables = Environment();
        WriteInt(count, variables.Length);
        WriteInt(size, variables.Sum(v => v.Length));
        return Success;
    }

    private int wasi_snapshot_preview1_environ_get(int pointers, int buffer)
    {
        foreach (var variable in Environment())
        {
            WriteInt(pointers, buffer);
            variable.CopyTo(At(buffer, variable.Length));
            pointers += 4;
            buffer += variable.Length;
        }
        return Success;
    }

    // Ending the process would take the game with it: only the call that asked for it fails.
    private void wasi_snapshot_preview1_proc_exit(int code) => throw new InvalidOperationException($"the mod called exit({code})");

    private int wasi_snapshot_preview1_proc_raise(int signal) => NotSupported;

    private int wasi_snapshot_preview1_sched_yield()
    {
        Thread.Yield();
        return Success;
    }

    private int wasi_snapshot_preview1_random_get(int buffer, int length)
    {
        RandomNumberGenerator.Fill(At(buffer, length));
        return Success;
    }

    // ---- Time ----

    private static long Nanoseconds(int clock) => clock == 0
        ? (DateTime.UtcNow - DateTime.UnixEpoch).Ticks * 100
        : (long)(Stopwatch.GetTimestamp() * (1e9 / Stopwatch.Frequency));

    private int wasi_snapshot_preview1_clock_time_get(int clock, long precision, int result)
    {
        WriteLong(result, Nanoseconds(clock));
        return Success;
    }

    private int wasi_snapshot_preview1_clock_res_get(int clock, int result)
    {
        WriteLong(result, 100);
        return Success;
    }

    // `std::thread::sleep`: the one thing waited for is a clock.
    private int wasi_snapshot_preview1_poll_oneoff(int subscriptions, int events, int count, int written)
    {
        for (var i = 0; i < count; i++)
        {
            var subscription = subscriptions + i * 48;
            var waitable = memory[subscription + 8];
            if (waitable == 0)
            {
                var clock = ReadInt(subscription + 16);
                var timeout = BinaryPrimitives.ReadInt64LittleEndian(At(subscription + 24, 8));
                var absolute = (memory[subscription + 40] & 1) != 0;
                var wait = absolute ? timeout - Nanoseconds(clock) : timeout;
                if (wait > 0) Thread.Sleep(TimeSpan.FromTicks(wait / 100));
            }
            var occurred = events + i * 32;
            At(occurred, 32).Clear();
            At(subscription, 8).CopyTo(At(occurred, 8));
            memory[occurred + 10] = waitable;
        }
        WriteInt(written, count);
        return Success;
    }

    // ---- Console and files ----

    // Standard output and error go to the game's log, a line at a time.
    private void Print(int stream, ReadOnlySpan<byte> bytes)
    {
        var pending = console[stream];
        foreach (var value in bytes)
        {
            if (value != '\n')
            {
                pending.WriteByte(value);
                continue;
            }
            var line = $"[{Vsf.ModId}] {Encoding.UTF8.GetString(pending.GetBuffer(), 0, (int)pending.Length)}";
            pending.SetLength(0);
            var logger = Vsf.Any?.Logger;
            if (logger == null) Console.WriteLine(line);
            else if (stream == 0) logger.Notification("{0}", line);
            else logger.Warning("{0}", line);
        }
    }

    private int Each(int vectors, int count, Func<int, int, int> transfer)
    {
        var total = 0;
        for (var i = 0; i < count; i++)
        {
            var length = ReadInt(vectors + i * 8 + 4);
            var moved = transfer(ReadInt(vectors + i * 8), length);
            total += moved;
            if (moved < length) break;
        }
        return total;
    }

    private int ReadFrom(FileStream stream, int vectors, int count) =>
        Each(vectors, count, (address, length) => stream.ReadAtLeast(At(address, length), length, false));

    private int WriteTo(FileStream stream, int vectors, int count) =>
        Each(vectors, count, (address, length) =>
        {
            stream.Write(At(address, length));
            return length;
        });

    private int wasi_snapshot_preview1_fd_write(int fd, int vectors, int count, int written) => Attempt(() =>
    {
        if (fd is 1 or 2)
        {
            WriteInt(written, Each(vectors, count, (address, length) =>
            {
                Print(fd - 1, At(address, length));
                return length;
            }));
            return;
        }
        var file = Open(fd);
        var stream = File(fd);
        if (file.Append) stream.Seek(0, SeekOrigin.End);
        WriteInt(written, WriteTo(stream, vectors, count));
        stream.Flush();
    });

    private int wasi_snapshot_preview1_fd_read(int fd, int vectors, int count, int read) => Attempt(() =>
        WriteInt(read, fd == 0 ? 0 : ReadFrom(File(fd), vectors, count)));

    private int wasi_snapshot_preview1_fd_pread(int fd, int vectors, int count, long offset, int read) => Attempt(() =>
    {
        var stream = File(fd);
        var position = stream.Position;
        stream.Position = offset;
        WriteInt(read, ReadFrom(stream, vectors, count));
        stream.Position = position;
    });

    private int wasi_snapshot_preview1_fd_pwrite(int fd, int vectors, int count, long offset, int written) => Attempt(() =>
    {
        var stream = File(fd);
        var position = stream.Position;
        stream.Position = offset;
        WriteInt(written, WriteTo(stream, vectors, count));
        stream.Flush();
        stream.Position = position;
    });

    private int wasi_snapshot_preview1_fd_seek(int fd, long offset, int whence, int result) => Attempt(() =>
        WriteLong(result, File(fd).Seek(offset, (SeekOrigin)whence)));

    private int wasi_snapshot_preview1_fd_tell(int fd, int result) => Attempt(() => WriteLong(result, File(fd).Position));

    private int wasi_snapshot_preview1_fd_sync(int fd) => Attempt(() => Open(fd).Stream?.Flush(true));

    private int wasi_snapshot_preview1_fd_datasync(int fd) => wasi_snapshot_preview1_fd_sync(fd);

    private int wasi_snapshot_preview1_fd_advise(int fd, long offset, long length, int advice) => Success;

    private int wasi_snapshot_preview1_fd_allocate(int fd, long offset, long length) => Attempt(() =>
    {
        var stream = File(fd);
        if (stream.Length < offset + length) stream.SetLength(offset + length);
    });

    private int wasi_snapshot_preview1_fd_close(int fd) => Attempt(() =>
    {
        Open(fd).Stream?.Dispose();
        descriptors[fd] = null;
    });

    private int wasi_snapshot_preview1_fd_renumber(int from, int to) => Attempt(() =>
    {
        var moved = Open(from);
        Open(to).Stream?.Dispose();
        descriptors[to] = moved;
        descriptors[from] = null;
    });

    private int wasi_snapshot_preview1_fd_prestat_get(int fd, int result)
    {
        if (fd != 3) return BadDescriptor;
        WriteInt(result, 0);
        WriteInt(result + 4, 1);
        return Success;
    }

    private int wasi_snapshot_preview1_fd_prestat_dir_name(int fd, int path, int length)
    {
        if (fd != 3) return BadDescriptor;
        memory[path] = (byte)'/';
        return Success;
    }

    private int wasi_snapshot_preview1_fd_fdstat_get(int fd, int result) => Attempt(() =>
    {
        var file = Open(fd);
        At(result, 24).Clear();
        memory[result] = (byte)(fd < 3 ? 2 : file.Stream == null ? 3 : 4);
        memory[result + 2] = (byte)(file.Append ? 1 : 0);
        WriteLong(result + 8, -1);
        WriteLong(result + 16, -1);
    });

    private int wasi_snapshot_preview1_fd_fdstat_set_flags(int fd, int flags) => Attempt(() => Open(fd).Append = (flags & 1) != 0);

    private int wasi_snapshot_preview1_fd_fdstat_set_rights(int fd, long rights, long inherited) => Success;

    private void Describe(string path, bool follow, int result)
    {
        FileSystemInfo info = Directory.Exists(path) ? new DirectoryInfo(path) : new FileInfo(path);
        var link = !follow && info.LinkTarget != null;
        if (!link && !info.Exists) throw new WasiError(NotFound);
        At(result, 64).Clear();
        memory[result + 16] = (byte)(link ? 7 : info is DirectoryInfo ? 3 : 4);
        WriteLong(result + 24, 1);
        WriteLong(result + 32, info is FileInfo file && file.Exists ? file.Length : 0);
        WriteLong(result + 40, Since(info.LastAccessTimeUtc));
        WriteLong(result + 48, Since(info.LastWriteTimeUtc));
        WriteLong(result + 56, Since(info.CreationTimeUtc));
    }

    private static long Since(DateTime time) => Math.Max(0, (time - DateTime.UnixEpoch).Ticks) * 100;

    private static DateTime? Time(long nanoseconds, int flags, int given, int now) =>
        (flags & now) != 0 ? DateTime.UtcNow
        : (flags & given) != 0 ? DateTime.UnixEpoch.AddTicks(nanoseconds / 100)
        : null;

    private static void Stamp(string path, long accessed, long modified, int flags)
    {
        if (Time(accessed, flags, 1, 2) is { } access) System.IO.File.SetLastAccessTimeUtc(path, access);
        if (Time(modified, flags, 4, 8) is { } write) System.IO.File.SetLastWriteTimeUtc(path, write);
    }

    private int wasi_snapshot_preview1_fd_filestat_get(int fd, int result) => Attempt(() =>
    {
        if (fd < 3)
        {
            At(result, 64).Clear();
            memory[result + 16] = 2;
            return;
        }
        Describe(Open(fd).Path, true, result);
    });

    private int wasi_snapshot_preview1_fd_filestat_set_size(int fd, long size) => Attempt(() => File(fd).SetLength(size));

    private int wasi_snapshot_preview1_fd_filestat_set_times(int fd, long accessed, long modified, int flags) =>
        Attempt(() => Stamp(Open(fd).Path, accessed, modified, flags));

    private int wasi_snapshot_preview1_path_filestat_get(int directory, int lookup, int path, int length, int result) =>
        Attempt(() => Describe(PathOf(directory, path, length), (lookup & 1) != 0, result));

    private int wasi_snapshot_preview1_path_filestat_set_times(int directory, int lookup, int path, int length, long accessed,
        long modified, int flags) => Attempt(() => Stamp(PathOf(directory, path, length), accessed, modified, flags));

    private int wasi_snapshot_preview1_path_open(int directory, int lookup, int path, int length, int how, long rights,
        long inherited, int flags, int result) => Attempt(() =>
    {
        var name = PathOf(directory, path, length);
        bool create = (how & 1) != 0, wantDirectory = (how & 2) != 0, exclusive = (how & 4) != 0, truncate = (how & 8) != 0;
        var file = new Descriptor { Path = name, Append = (flags & 1) != 0 };
        if (Directory.Exists(name))
        {
            if (create && exclusive) throw new WasiError(Exists);
        }
        else
        {
            if (wantDirectory) throw new WasiError(System.IO.File.Exists(name) ? NotDirectory : NotFound);
            var write = (rights & 64) != 0;
            var mode = create && exclusive ? FileMode.CreateNew
                : create && truncate ? FileMode.Create
                : create ? FileMode.OpenOrCreate
                : truncate ? FileMode.Truncate
                : FileMode.Open;
            var access = !write && mode == FileMode.Open ? FileAccess.Read
                : (rights & 2) != 0 || mode == FileMode.Open ? FileAccess.ReadWrite
                : FileAccess.Write;
            if (create && exclusive && System.IO.File.Exists(name)) throw new WasiError(Exists);
            file.Stream = new FileStream(name, mode, access, FileShare.ReadWrite | FileShare.Delete);
        }
        var fd = descriptors.IndexOf(null, 4);
        if (fd < 0)
        {
            fd = descriptors.Count;
            descriptors.Add(null);
        }
        descriptors[fd] = file;
        WriteInt(result, fd);
    });

    private int wasi_snapshot_preview1_fd_readdir(int fd, int buffer, int length, long cookie, int used) => Attempt(() =>
    {
        var directory = Open(fd);
        if (cookie == 0 || directory.Listing == null)
            directory.Listing = Directory.GetFileSystemEntries(directory.Path);
        var written = 0;
        var entry = new byte[24];
        for (var i = (int)cookie; i < directory.Listing.Length && written < length; i++)
        {
            var path = directory.Listing[i];
            var name = Encoding.UTF8.GetBytes(System.IO.Path.GetFileName(path));
            var info = new FileInfo(path);
            BinaryPrimitives.WriteInt64LittleEndian(entry, i + 1);
            BinaryPrimitives.WriteInt64LittleEndian(entry.AsSpan(8), 0);
            BinaryPrimitives.WriteInt32LittleEndian(entry.AsSpan(16), name.Length);
            entry[20] = (byte)(info.LinkTarget != null ? 7 : Directory.Exists(path) ? 3 : 4);
            // What does not fit is cut short; Rust then asks again from that entry.
            foreach (var part in new[] { entry, name })
            {
                var fits = Math.Min(part.Length, length - written);
                part.AsSpan(0, fits).CopyTo(At(buffer + written, fits));
                written += fits;
            }
        }
        WriteInt(used, written);
    });

    private int wasi_snapshot_preview1_path_create_directory(int directory, int path, int length) => Attempt(() =>
    {
        var name = PathOf(directory, path, length);
        if (Directory.Exists(name) || System.IO.File.Exists(name)) throw new WasiError(Exists);
        if (!Directory.Exists(System.IO.Path.GetDirectoryName(name))) throw new WasiError(NotFound);
        Directory.CreateDirectory(name);
    });

    private int wasi_snapshot_preview1_path_remove_directory(int directory, int path, int length) => Attempt(() =>
    {
        var name = PathOf(directory, path, length);
        if (!Directory.Exists(name)) throw new WasiError(System.IO.File.Exists(name) ? NotDirectory : NotFound);
        if (Directory.EnumerateFileSystemEntries(name).Any()) throw new WasiError(NotEmpty);
        Directory.Delete(name);
    });

    private int wasi_snapshot_preview1_path_unlink_file(int directory, int path, int length) => Attempt(() =>
    {
        var name = PathOf(directory, path, length);
        if (Directory.Exists(name) && new DirectoryInfo(name).LinkTarget == null) throw new WasiError(IsDirectory);
        if (!System.IO.File.Exists(name) && new FileInfo(name).LinkTarget == null) throw new WasiError(NotFound);
        System.IO.File.Delete(name);
    });

    private int wasi_snapshot_preview1_path_rename(int directory, int path, int length, int target, int renamed, int renamedLength) =>
        Attempt(() =>
        {
            var from = PathOf(directory, path, length);
            var to = PathOf(target, renamed, renamedLength);
            if (Directory.Exists(from)) Directory.Move(from, to);
            else System.IO.File.Move(from, to, true);
        });

    private int wasi_snapshot_preview1_path_symlink(int path, int length, int directory, int link, int linkLength) => Attempt(() =>
        System.IO.File.CreateSymbolicLink(PathOf(directory, link, linkLength), Text(path, length)));

    private int wasi_snapshot_preview1_path_readlink(int directory, int path, int length, int buffer, int capacity, int used) =>
        Attempt(() =>
        {
            var target = new FileInfo(PathOf(directory, path, length)).LinkTarget ?? throw new WasiError(Invalid);
            var bytes = Encoding.UTF8.GetBytes(target);
            var fits = Math.Min(bytes.Length, capacity);
            bytes.AsSpan(0, fits).CopyTo(At(buffer, fits));
            WriteInt(used, fits);
        });

    private int wasi_snapshot_preview1_path_link(int directory, int lookup, int path, int length, int target, int link,
        int linkLength) => NotSupported;

    // ---- Sockets, which a WebAssembly module cannot open ----

    private int wasi_snapshot_preview1_sock_accept(int fd, int flags, int result) => NotSupported;
    private int wasi_snapshot_preview1_sock_recv(int fd, int vectors, int count, int flags, int read, int result) => NotSupported;
    private int wasi_snapshot_preview1_sock_send(int fd, int vectors, int count, int flags, int written) => NotSupported;
    private int wasi_snapshot_preview1_sock_shutdown(int fd, int how) => NotSupported;
}
