using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.Runtime.InteropServices;

/// Reads what Windows knows about a process: its memory by kind, and its threads.
public static class Probe {
    [StructLayout(LayoutKind.Sequential)] struct Counters {
        public uint cb, Faults; public ulong PeakSet, Set, a, b, c, d, Pagefile, PeakPagefile, PrivateUsage, PrivateSet, SharedCommit;
    }
    [StructLayout(LayoutKind.Sequential)] struct Region {
        public ulong Base, Allocation; public uint AllocationProtect; public ushort Partition; public ulong Size; public uint State, Protect, Type;
    }
    [StructLayout(LayoutKind.Sequential)] struct Page { public ulong Address, Attributes; }
    [StructLayout(LayoutKind.Sequential)] struct Io { public ulong r, w, o, Read, Written, Other; }
    [DllImport("kernel32")] static extern bool K32GetProcessMemoryInfo(IntPtr process, ref Counters counters, uint size);
    [DllImport("kernel32")] static extern UIntPtr VirtualQueryEx(IntPtr process, UIntPtr address, out Region region, UIntPtr size);
    [DllImport("kernel32")] static extern bool K32QueryWorkingSetEx(IntPtr process, [In, Out] Page[] pages, uint size);
    [DllImport("kernel32")] static extern bool GetProcessIoCounters(IntPtr process, out Io io);
    [DllImport("kernel32")] static extern IntPtr OpenThread(uint access, bool inherit, int id);
    [DllImport("kernel32")] static extern int GetThreadDescription(IntPtr thread, out IntPtr name);
    [DllImport("kernel32")] static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32")] static extern bool ReadProcessMemory(IntPtr process, ulong address, byte[] into, UIntPtr size, IntPtr read);
    [DllImport("ntdll")] static extern int NtQueryInformationProcess(IntPtr process, int kind, ulong[] basic, int size, IntPtr length);
    [DllImport("user32")] public static extern bool PostMessageW(IntPtr window, uint message, UIntPtr w, IntPtr l);
    [DllImport("user32")] public static extern bool ShowWindow(IntPtr window, int how);
    [DllImport("user32")] public static extern bool SetForegroundWindow(IntPtr window);

    public class Reading {
        public double PrivateSet, Set, PrivateBytes, PeakPrivate, Written, Read, Cpu; public int Handles, Threads;
        public DateTime At; public Dictionary<string, double> ThreadTimes;
    }
    const double MB = 1048576;

    public static Reading Read(Process process) {
        process.Refresh();
        var counters = new Counters(); counters.cb = (uint)Marshal.SizeOf<Counters>();
        if (!K32GetProcessMemoryInfo(process.Handle, ref counters, counters.cb)) throw new Exception("no memory counters");
        GetProcessIoCounters(process.Handle, out var io);
        var times = new Dictionary<string, double>();
        foreach (ProcessThread thread in process.Threads) {
            try { times[thread.Id + " " + Name(thread.Id)] = thread.TotalProcessorTime.TotalMilliseconds; } catch { }
        }
        return new Reading {
            PrivateSet = counters.PrivateSet / MB, Set = counters.Set / MB, PrivateBytes = counters.PrivateUsage / MB,
            PeakPrivate = counters.PeakPagefile / MB, Written = io.Written / MB, Read = io.Read / MB,
            Cpu = process.TotalProcessorTime.TotalSeconds, Handles = process.HandleCount, Threads = process.Threads.Count,
            At = DateTime.UtcNow, ThreadTimes = times,
        };
    }

    static ulong Word(Process process, ulong address) {
        var bytes = new byte[8];
        return ReadProcessMemory(process.Handle, address, bytes, (UIntPtr)8, IntPtr.Zero) ? BitConverter.ToUInt64(bytes) : 0;
    }

    /// The kind of every heap, the one of the process first: Windows marks them.
    public static string Heaps(Process process) {
        var basic = new ulong[6];
        if (NtQueryInformationProcess(process.Handle, 0, basic, 48, IntPtr.Zero) != 0) return "unknown heaps";
        var block = basic[1]; var count = (uint)Word(process, block + 0xE8); var list = Word(process, block + 0xF0);
        string Kind(ulong heap) => (uint)Word(process, heap + 0x10) switch { 0xDDEEDDEE => "segment", 0xFFEEFFEE => "nt", var other => other.ToString("x") };
        var all = Enumerable.Range(0, (int)Math.Min(count, 32)).Select(it => Kind(Word(process, list + (ulong)it * 8)));
        return "  heap of the process: " + Kind(Word(process, block + 0x30)) + "; all: " + string.Join(" ", all);
    }

    static string Name(int id) {
        var thread = OpenThread(0x1000, false, id);
        if (thread == IntPtr.Zero) return "?";
        try {
            if (GetThreadDescription(thread, out var text) < 0 || text == IntPtr.Zero) return "-";
            var name = Marshal.PtrToStringUni(text); return string.IsNullOrEmpty(name) ? "-" : name;
        } finally { CloseHandle(thread); }
    }

    public static string Busy(Reading before, Reading after) {
        var spent = after.ThreadTimes.Select(it => (it.Key, it.Value - (before.ThreadTimes.TryGetValue(it.Key, out var old) ? old : 0)));
        return string.Join(", ", spent.Where(it => it.Item2 >= 15).OrderByDescending(it => it.Item2).Take(8)
            .Select(it => it.Key.Substring(it.Key.IndexOf(' ') + 1) + " " + it.Item2.ToString("0") + " ms"));
    }

    /// Committed and private resident megabytes by kind, the largest private blocks and modules.
    public static string Map(Process process) {
        var kinds = new SortedDictionary<string, double[]>(); var blocks = new Dictionary<ulong, double[]>(); var images = new Dictionary<ulong, double>();
        ulong address = 0; var stacks = new HashSet<ulong>();
        while (VirtualQueryEx(process.Handle, (UIntPtr)address, out var region, (UIntPtr)Marshal.SizeOf<Region>()) != UIntPtr.Zero) {
            address = region.Base + region.Size;
            if (region.State != 0x1000) { if (address == 0) break; continue; }
            if ((region.Protect & 0x100) != 0 && region.Type == 0x20000) stacks.Add(region.Allocation);
            double resident = 0; ulong left = region.Size / 4096, page = region.Base;
            while (left > 0 && region.Type != 0x40000) {
                var many = (int)Math.Min(left, 65536); var pages = new Page[many];
                for (var i = 0; i < many; i++) pages[i].Address = page + (ulong)i * 4096;
                K32QueryWorkingSetEx(process.Handle, pages, (uint)(many * 16));
                resident += pages.Count(it => (it.Attributes & 1) != 0 && (it.Attributes >> 15 & 1) == 0) * 4096 / MB;
                left -= (ulong)many; page += (ulong)many * 4096;
            }
            var kind = region.Type == 0x20000 ? stacks.Contains(region.Allocation) ? "stacks" : "private" : region.Type == 0x40000 ? "mapped" : "image";
            if (!kinds.ContainsKey(kind)) kinds[kind] = new double[2];
            kinds[kind][0] += region.Size / MB; kinds[kind][1] += resident;
            if (kind == "private") {
                if (!blocks.ContainsKey(region.Allocation)) blocks[region.Allocation] = new double[2];
                blocks[region.Allocation][0] += region.Size / MB; blocks[region.Allocation][1] += resident;
            }
            if (kind == "image") images[region.Allocation] = (images.TryGetValue(region.Allocation, out var had) ? had : 0) + resident;
        }
        var names = process.Modules.Cast<ProcessModule>().ToDictionary(it => (ulong)it.BaseAddress.ToInt64(), it => it.ModuleName);
        var lines = kinds.Select(it => $"  {it.Key}: {it.Value[0]:0.0} MB committed, {it.Value[1]:0.0} MB private and resident").ToList();
        lines.Add($"  {blocks.Count} private blocks, largest (committed/resident): " + string.Join(" ", blocks.Values.OrderByDescending(it => it[0]).Take(24).Select(it => $"{it[0]:0.0}/{it[1]:0.0}")));
        lines.Add("  modules: " + string.Join(" ", images.OrderByDescending(it => it.Value).Take(12).Select(it => $"{(names.TryGetValue(it.Key, out var name) ? name : "?")} {it.Value:0.0}")));
        lines.Add(Heaps(process));
        return string.Join("\n", lines);
    }
}
