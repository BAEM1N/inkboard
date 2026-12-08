# exe 파일에 .ico 아이콘을 리소스로 넣는다 (RT_ICON + RT_GROUP_ICON, ID 1)
# 사용: powershell -File set-icon.ps1 <exe> <ico>
param([string]$Exe, [string]$Ico)

Add-Type @'
using System;
using System.IO;
using System.Runtime.InteropServices;
public static class IconRes {
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern IntPtr BeginUpdateResource(string file, bool deleteExisting);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool UpdateResource(IntPtr h, IntPtr type, IntPtr name, ushort lang, byte[] data, uint size);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool EndUpdateResource(IntPtr h, bool discard);

    public static void Apply(string exe, string ico) {
        byte[] f = File.ReadAllBytes(ico);
        int count = BitConverter.ToUInt16(f, 4);
        IntPtr h = BeginUpdateResource(exe, false);
        if (h == IntPtr.Zero) throw new Exception("BeginUpdateResource failed: " + Marshal.GetLastWin32Error());
        var grp = new MemoryStream();
        var w = new BinaryWriter(grp);
        w.Write((ushort)0); w.Write((ushort)1); w.Write((ushort)count);
        for (int i = 0; i < count; i++) {
            int e = 6 + i * 16;
            int size = BitConverter.ToInt32(f, e + 8);
            int off = BitConverter.ToInt32(f, e + 12);
            byte[] img = new byte[size];
            Array.Copy(f, off, img, 0, size);
            if (!UpdateResource(h, (IntPtr)3, (IntPtr)(i + 1), 0, img, (uint)size))
                throw new Exception("RT_ICON failed: " + Marshal.GetLastWin32Error());
            w.Write(f, e, 8);              // 폭, 높이, 색 수, 예약, planes, bpp
            w.Write(size);                 // 크기
            w.Write((ushort)(i + 1));      // 아이콘 ID
        }
        byte[] g = grp.ToArray();
        if (!UpdateResource(h, (IntPtr)14, (IntPtr)1, 0, g, (uint)g.Length))
            throw new Exception("RT_GROUP_ICON failed: " + Marshal.GetLastWin32Error());
        if (!EndUpdateResource(h, false)) throw new Exception("EndUpdateResource failed: " + Marshal.GetLastWin32Error());
    }
}
'@
[IconRes]::Apply((Resolve-Path $Exe).Path, (Resolve-Path $Ico).Path)
"icon set: $Exe"
