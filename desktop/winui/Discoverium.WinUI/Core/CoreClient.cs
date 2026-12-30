using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace Discoverium.WinUI.Core;

/// <summary>The C functions of discoverium_ffi.dll (see crates/discoverium-ffi).</summary>
internal static unsafe partial class Native
{
    private const string Lib = "discoverium_ffi";

    [LibraryImport(Lib, StringMarshalling = StringMarshalling.Utf8)]
    internal static partial IntPtr dsc_open(string? dataPath);

    [LibraryImport(Lib, StringMarshalling = StringMarshalling.Utf8)]
    internal static partial IntPtr dsc_open_offline(string dataPath);

    [LibraryImport(Lib, StringMarshalling = StringMarshalling.Utf8)]
    internal static partial IntPtr dsc_call(IntPtr core, string command, string? argsJson);

    [LibraryImport(Lib)]
    internal static partial void dsc_free(IntPtr text);

    [LibraryImport(Lib)]
    internal static partial void dsc_set_on_change(IntPtr core, delegate* unmanaged[Cdecl]<IntPtr, void> f, IntPtr ctx);

    [LibraryImport(Lib)]
    internal static partial void dsc_close(IntPtr core);
}

/// <summary>An error the core reported (`{"error": "…"}`).</summary>
public sealed class CoreException(string message) : Exception(message);

/// <summary>
/// The Rust core, as the pages use it: <c>Get&lt;T&gt;("apps")</c>, <c>Send("set_toggle", new { key, on })</c>.
/// <see cref="Changed"/> fires on a worker thread after every change.
/// </summary>
public sealed unsafe class CoreClient : IDisposable
{
    public static readonly JsonSerializerOptions Json = new()
    {
        PropertyNamingPolicy = JsonNamingPolicy.SnakeCaseLower,
        PropertyNameCaseInsensitive = true,
    };

    private IntPtr _core;
    private GCHandle _self;

    public event Action? Changed;

    private CoreClient(IntPtr core)
    {
        _core = core;
        _self = GCHandle.Alloc(this);
        Native.dsc_set_on_change(_core, &OnChange, GCHandle.ToIntPtr(_self));
    }

    /// <summary>
    /// The real data file, or with DISCOVERIUM_DATA set, that file with no
    /// background services (for tests on a copy).
    /// </summary>
    public static CoreClient Open()
    {
        var copy = Environment.GetEnvironmentVariable("DISCOVERIUM_DATA");
        var core = string.IsNullOrEmpty(copy) ? Native.dsc_open(null) : Native.dsc_open_offline(copy);
        if (core == IntPtr.Zero)
            throw new CoreException("The Discoverium core didn't start.");
        return new CoreClient(core);
    }

    public JsonNode? Call(string command, object? args = null)
    {
        var json = args is null ? null : JsonSerializer.Serialize(args, Json);
        var answer = Native.dsc_call(_core, command, json);
        try
        {
            var node = JsonNode.Parse(Marshal.PtrToStringUTF8(answer) ?? "{}");
            if (node?["error"] is JsonNode e)
                throw new CoreException(e.GetValue<string>());
            return node?["ok"];
        }
        finally
        {
            Native.dsc_free(answer);
        }
    }

    public T Get<T>(string command, object? args = null) =>
        Call(command, args).Deserialize<T>(Json) ?? throw new CoreException($"{command}: no answer");

    public void Send(string command, object? args = null) => Call(command, args);

    [UnmanagedCallersOnly(CallConvs = [typeof(CallConvCdecl)])]
    private static void OnChange(IntPtr ctx)
    {
        if (GCHandle.FromIntPtr(ctx).Target is CoreClient c)
            c.Changed?.Invoke();
    }

    public void Dispose()
    {
        if (_core == IntPtr.Zero) return;
        Native.dsc_set_on_change(_core, null, IntPtr.Zero);
        Native.dsc_close(_core);
        _core = IntPtr.Zero;
        _self.Free();
    }
}
