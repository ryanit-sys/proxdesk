param([string]$Exe=".\target\release\proxdesk.exe")
$ErrorActionPreference='Stop'
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class IconWriter{
 [DllImport("kernel32", CharSet=CharSet.Unicode)] public static extern IntPtr BeginUpdateResource(string file,bool delete);
 [DllImport("kernel32", CharSet=CharSet.Unicode)] public static extern bool UpdateResource(IntPtr h,IntPtr type,IntPtr name,ushort lang,byte[] bytes,int size);
 [DllImport("kernel32", CharSet=CharSet.Unicode)] public static extern bool EndUpdateResource(IntPtr h,bool discard);
}
"@
$data=[IO.File]::ReadAllBytes("$PSScriptRoot\ProxDesk.ico")
$h=[IconWriter]::BeginUpdateResource((Resolve-Path $Exe).Path,$false)
if(!$h){throw "Cannot open EXE"}
$group=[IO.MemoryStream]::new();$group.Write($data,0,6)
for($i=0;$i -lt $data[4];$i++){
 $j=6+16*$i;$len=[BitConverter]::ToInt32($data,$j+8);$start=[BitConverter]::ToInt32($data,$j+12)
 $image=[byte[]]::new($len);[Array]::Copy($data,$start,$image,0,$len)
 $group.Write($data,$j,12);$group.WriteByte($i+1);$group.WriteByte(0)
 if(![IconWriter]::UpdateResource($h,3,($i+1),0,$image,$len)){throw "Cannot write image"}
}
if(![IconWriter]::UpdateResource($h,14,1,0,$group.ToArray(),$group.Length)){throw "Cannot write icon"}
if(![IconWriter]::EndUpdateResource($h,$false)){throw "Cannot save resources"}
