#!/usr/bin/env python3
"""Writes arksense.wxs for wixl (msitools) from a staged folder, then builds the MSI.

usage: make_msi.py STAGE_DIR VERSION OUT.msi
STAGE_DIR holds arksense.exe, WebView2Loader.dll, README.md, CREDITS.md,
third-party/, modules/ and redist/.
"""
import hashlib, os, subprocess, sys, uuid

stage, version, out = sys.argv[1], sys.argv[2], sys.argv[3]
here = os.path.dirname(os.path.abspath(__file__))
UPGRADE = "6E1B3C55-2E0B-4D8A-9C1F-0A7D5B1E9A31"  # never change: lets new MSIs replace old ones
NS = uuid.UUID("0b8f2c3e-7d1a-4a52-9e1f-3c2d4b5a6e7f")

def guid(key):
    return str(uuid.uuid5(NS, key)).upper()

def ident(prefix, rel):
    h = hashlib.sha1(rel.encode()).hexdigest()[:12]
    return f"{prefix}_{h}"

dirs_xml = []
comps = []

def walk(rel_dir, indent):
    full = os.path.join(stage, rel_dir)
    lines = []
    for name in sorted(os.listdir(full)):
        rel = os.path.join(rel_dir, name) if rel_dir else name
        p = os.path.join(full, name)
        if os.path.isdir(p):
            did = ident("D", rel)
            lines.append(f'{indent}<Directory Id="{did}" Name="{name}">')
            lines.extend(walk(rel, indent + "  "))
            lines.append(f'{indent}</Directory>')
        else:
            fid = "arksense.exe" if rel == "arksense.exe" else ident("F", rel)
            cid = ident("C", rel)
            comps.append(cid)
            lines.append(f'{indent}<Component Id="{cid}" Guid="{guid(rel)}" Win64="yes">')
            lines.append(f'{indent}  <File Id="{fid}" Name="{name}" Source="{p}" KeyPath="yes"/>')
            lines.append(f'{indent}</Component>')
    return lines

tree = "\n".join(walk("", "          "))
refs = "\n".join(f'      <ComponentRef Id="{c}"/>' for c in comps)

wxs = f'''<?xml version="1.0" encoding="utf-8"?>
<Wix xmlns="http://schemas.microsoft.com/wix/2006/wi">
  <Product Id="*" Name="ArkSense" Language="1033" Version="{version}" Manufacturer="Ark-Devs" UpgradeCode="{UPGRADE}">
    <Package InstallerVersion="500" Compressed="yes" InstallScope="perMachine"
             Description="ArkSense {version}" Comments="Lighting, fans and sensors in one app"/>
    <Media Id="1" Cabinet="arksense.cab" EmbedCab="yes"/>
    <Icon Id="arksense.ico" SourceFile="{here}/../../crates/arklight-app/icons/icon.ico"/>
    <Property Id="ARPPRODUCTICON" Value="arksense.ico"/>
    <Property Id="ARPURLINFOABOUT" Value="https://arkdevs.xyz"/>
    <!-- Found on PATH, which always has System32. -->
    <Property Id="CMDEXE" Value="cmd.exe"/>
    <!-- Always copy ArkSense's own files, even when a file's version looks the
         same as the one installed (0.6.4 and 0.7.0 both said 0.6.4 inside). -->
    <Property Id="REINSTALLMODE" Value="amus"/>
    <UIRef Id="WixUI_Minimal"/>

    <Upgrade Id="{UPGRADE}">
      <UpgradeVersion Minimum="0.0.0" Maximum="{version}" IncludeMaximum="no" Property="OLDERFOUND"/>
      <UpgradeVersion Minimum="{version}" IncludeMinimum="no" OnlyDetect="yes" Property="NEWERFOUND"/>
    </Upgrade>

    <Directory Id="TARGETDIR" Name="SourceDir">
      <Directory Id="ProgramFiles64Folder">
        <Directory Id="INSTALLDIR" Name="ArkSense">
{tree}
          <Component Id="C_reg" Guid="{guid('install-dir-reg')}" Win64="yes">
            <RegistryValue Root="HKLM" Key="Software\\ArkSense" Name="InstallDir" Type="string" Value="[INSTALLDIR]" KeyPath="yes"/>
          </Component>
          <Directory Id="COMPONENTSDIR" Name="components">
            <Component Id="C_componentsdir" Guid="{guid('components-dir')}" Win64="yes">
              <CreateFolder/>
            </Component>
          </Directory>
        </Directory>
      </Directory>
      <Directory Id="ProgramMenuFolder">
        <Component Id="C_menu" Guid="{guid('start-menu')}" Win64="yes">
          <Shortcut Id="S_menu" Name="ArkSense" Target="[INSTALLDIR]arksense.exe" WorkingDirectory="INSTALLDIR" Icon="arksense.ico"/>
          <RegistryValue Root="HKLM" Key="Software\\ArkSense" Name="MenuShortcut" Type="integer" Value="1" KeyPath="yes"/>
        </Component>
      </Directory>
      <Directory Id="DesktopFolder">
        <Component Id="C_desktop" Guid="{guid('desktop')}" Win64="yes">
          <Shortcut Id="S_desktop" Name="ArkSense" Target="[INSTALLDIR]arksense.exe" WorkingDirectory="INSTALLDIR" Icon="arksense.ico"/>
          <RegistryValue Root="HKLM" Key="Software\\ArkSense" Name="DesktopShortcut" Type="integer" Value="1" KeyPath="yes"/>
        </Component>
      </Directory>
    </Directory>

    <Feature Id="Main" Title="ArkSense" Level="1">
{refs}
      <ComponentRef Id="C_componentsdir"/>
      <ComponentRef Id="C_menu"/>
      <ComponentRef Id="C_desktop"/>
      <ComponentRef Id="C_reg"/>
    </Feature>

    <!-- Setup steps. They run as SYSTEM after the files are copied. A failed
         download only skips that part; ArkSense's Settings page can retry it. -->
    <CustomAction Id="CA_StopOld" Property="CMDEXE" ExeCommand="/c taskkill.exe /IM arksense.exe /F" Execute="deferred" Impersonate="no" Return="ignore"/>
    <CustomAction Id="CA_RemoveNsis" Property="CMDEXE" ExeCommand="/c if exist &quot;[INSTALLDIR]uninstall.exe&quot; ( &quot;[INSTALLDIR]uninstall.exe&quot; /S _?=[INSTALLDIR] &amp; del /f /q &quot;[INSTALLDIR]uninstall.exe&quot; )" Execute="deferred" Impersonate="no" Return="ignore"/>
    <CustomAction Id="CA_WebView2" FileKey="arksense.exe" ExeCommand="--install-component webview2" Execute="deferred" Impersonate="no" Return="ignore"/>
    <CustomAction Id="CA_PawnIO" FileKey="arksense.exe" ExeCommand="--install-component pawnio" Execute="deferred" Impersonate="no" Return="ignore"/>
    <CustomAction Id="CA_OpenRGB" FileKey="arksense.exe" ExeCommand="--install-component openrgb" Execute="deferred" Impersonate="no" Return="ignore"/>
    <CustomAction Id="CA_Autostart" FileKey="arksense.exe" ExeCommand="--autostart on --user &quot;[LogonUser]&quot;" Execute="deferred" Impersonate="no" Return="ignore"/>
    <CustomAction Id="CA_Launch" Property="CMDEXE" ExeCommand="/c schtasks.exe /run /tn ArkSense" Execute="deferred" Impersonate="no" Return="asyncNoWait"/>
    <CustomAction Id="CA_UnAutostart" FileKey="arksense.exe" ExeCommand="--autostart off" Execute="deferred" Impersonate="no" Return="ignore"/>
    <CustomAction Id="CA_CleanComponents" Property="CMDEXE" ExeCommand="/c rd /s /q &quot;[INSTALLDIR]components&quot;" Execute="deferred" Impersonate="no" Return="ignore"/>

    <!-- Fixed numbers: wixl places Before/After custom actions in the wrong spots.
         Standard actions: InstallInitialize 1500, RemoveFiles 3500,
         InstallFiles 4000, InstallFinalize 6600. -->
    <InstallExecuteSequence>
      <!-- Windows Installer only allows this between InstallValidate (1400)
           and InstallInitialize (1500), or straight after one of the
           script actions; 1550 behind other steps was error 2613.
           0.7.1: close the running ArkSense first (as SYSTEM, so it works
           on the admin copy), run that step now with InstallExecute, and only
           then remove the old version. Before, the old version was removed
           while ArkSense still ran, so Windows couldn't replace arksense.exe
           and the old one kept running. -->
      <Custom Action="CA_StopOld" Sequence="1510">1</Custom>
      <InstallExecute Sequence="1520"/>
      <RemoveExistingProducts Sequence="1530"/>
      <Custom Action="CA_RemoveNsis" Sequence="1540">NOT REMOVE</Custom>
      <Custom Action="CA_UnAutostart" Sequence="3490">REMOVE="ALL" AND NOT UPGRADINGPRODUCTCODE</Custom>
      <Custom Action="CA_CleanComponents" Sequence="3510">REMOVE="ALL" AND NOT UPGRADINGPRODUCTCODE</Custom>
      <Custom Action="CA_WebView2" Sequence="4010">NOT REMOVE</Custom>
      <Custom Action="CA_PawnIO" Sequence="4020">NOT REMOVE</Custom>
      <Custom Action="CA_OpenRGB" Sequence="4030">NOT REMOVE</Custom>
      <Custom Action="CA_Autostart" Sequence="4040">NOT REMOVE</Custom>
      <Custom Action="CA_Launch" Sequence="4050">NOT REMOVE AND UILevel &gt;= 4</Custom>
    </InstallExecuteSequence>
  </Product>
</Wix>
'''
wxs_path = os.path.join(here, "arksense.wxs")
open(wxs_path, "w").write(wxs)
# wixl's licence page reads License.rtf from the working folder.
subprocess.run(["wixl", "-v", "-a", "x64", "--ext", "ui", "-o", out, wxs_path], check=True, cwd=here)
print("wrote", out)
