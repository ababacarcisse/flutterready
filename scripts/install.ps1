# FlutterReady installer for Windows (Windows PowerShell 5.1 and PowerShell 7).
#
#   irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex
#
# What it does, in order:
#   1. Finds the version: $env:FLUTTERREADY_VERSION, or the latest GitHub release.
#   2. Downloads ready-<version>-x86_64-pc-windows-msvc.zip and SHA256SUMS from
#      the GitHub release into a temporary directory, over https only.
#   3. Checks the zip's SHA-256 against SHA256SUMS and stops on a mismatch.
#   4. Copies ready.exe to $env:FLUTTERREADY_INSTALL_DIR, or by default
#      %LOCALAPPDATA%\Programs\flutterready\bin.
#   5. Adds that directory to your user PATH (not the system PATH) if it is
#      missing, and to the PATH of the current session.
#   6. Prints the installed version.
# It needs no administrator rights.
#
# Settings (environment variables):
#   FLUTTERREADY_VERSION       Version to install, for example 0.2.0 or v0.2.0.
#   FLUTTERREADY_INSTALL_DIR   Directory for ready.exe.
#   FLUTTERREADY_DOWNLOAD_URL  For testing the installer only: base URL that holds
#                              the zip and SHA256SUMS instead of the GitHub release.
#                              Needs FLUTTERREADY_VERSION.
#
# Example, pinned version:
#   $env:FLUTTERREADY_VERSION = '0.2.0'; irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex
#
# Everything runs inside a script block: with `iex` the script runs in your
# own session, so this keeps its variables and settings out of it. Errors are
# thrown, never `exit`, which would close your PowerShell window.

& {
    $ErrorActionPreference = 'Stop'
    # Invoke-WebRequest is much slower with the progress bar in PowerShell 5.1.
    $ProgressPreference = 'SilentlyContinue'
    Set-StrictMode -Version 2.0

    $RepoUrl = 'https://github.com/ababacarcisse/flutterready'
    $Target = 'x86_64-pc-windows-msvc'

    function Say([string] $Message) { Write-Host "flutterready: $Message" }
    function Warn([string] $Message) { Write-Warning "flutterready: $Message" }

    # PowerShell 5.1 can default to TLS 1.0, which GitHub refuses.
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $OnWindows = [Environment]::OSVersion.Platform -eq [PlatformID]::Win32NT
    $TestUrl = $env:FLUTTERREADY_DOWNLOAD_URL
    if (-not $OnWindows -and -not $TestUrl) {
        throw 'flutterready: this installer is for Windows. On macOS and Linux use: curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | sh'
    }

    # CPU: only an x86_64 build is published for Windows. Windows on ARM runs
    # it through its built-in x64 emulation.
    $Arch = $null
    try {
        $Arch = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
    } catch {
        # Older .NET Framework without RuntimeInformation: use the environment.
        $Arch = $env:PROCESSOR_ARCHITEW6432
        if (-not $Arch) { $Arch = $env:PROCESSOR_ARCHITECTURE }
    }
    switch -Regex ($Arch) {
        '^(X64|AMD64)$' { }
        '^(Arm64|ARM64)$' {
            Warn 'Windows on ARM: installing the x86_64 build, which runs under Windows x64 emulation.'
        }
        default { throw "flutterready: unsupported CPU '$Arch'. Build from source: cargo install --git $RepoUrl --locked" }
    }

    # Version. The zip name carries the version without the "v".
    if ($env:FLUTTERREADY_VERSION) {
        $Version = $env:FLUTTERREADY_VERSION -replace '^v', ''
    } elseif ($TestUrl) {
        throw 'flutterready: FLUTTERREADY_DOWNLOAD_URL needs FLUTTERREADY_VERSION'
    } else {
        # .../releases/latest redirects to .../releases/tag/<tag>: follow the
        # redirect and read the tag from the final URL. No API call, so no
        # rate limit.
        $Response = Invoke-WebRequest -Uri "$RepoUrl/releases/latest" -Method Head -UseBasicParsing
        $Base = $Response.BaseResponse
        if ($Base.PSObject.Properties['ResponseUri']) {
            $Final = $Base.ResponseUri.AbsoluteUri                 # PowerShell 5.1
        } else {
            $Final = $Base.RequestMessage.RequestUri.AbsoluteUri   # PowerShell 7
        }
        if ($Final -notmatch '/releases/tag/v?([^/]+)$') {
            throw "flutterready: no FlutterReady release found at $RepoUrl/releases"
        }
        $Version = $Matches[1]
    }
    # The version goes into file names and URLs: plain characters only.
    if ($Version -notmatch '^[0-9A-Za-z.-]+$') {
        throw "flutterready: invalid version '$Version'"
    }

    if ($TestUrl) {
        $BaseUrl = $TestUrl.TrimEnd('/')
        Warn "test mode: downloading from $BaseUrl instead of the GitHub release"
    } else {
        $BaseUrl = "$RepoUrl/releases/download/v$Version"
    }

    if ($env:FLUTTERREADY_INSTALL_DIR) {
        $InstallDir = $env:FLUTTERREADY_INSTALL_DIR
    } elseif ($env:LOCALAPPDATA) {
        $InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\flutterready\bin'
    } else {
        throw 'flutterready: LOCALAPPDATA is not set; set FLUTTERREADY_INSTALL_DIR'
    }

    $Name = "ready-$Version-$Target"
    $Zip = "$Name.zip"
    Say "installing FlutterReady $Version ($Target) into $InstallDir"

    $Temp = Join-Path ([IO.Path]::GetTempPath()) ("flutterready-" + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $Temp | Out-Null
    try {
        $ZipPath = Join-Path $Temp $Zip
        $SumsPath = Join-Path $Temp 'SHA256SUMS'
        Say "downloading $BaseUrl/$Zip"
        try {
            Invoke-WebRequest -Uri "$BaseUrl/$Zip" -OutFile $ZipPath -UseBasicParsing
        } catch {
            throw "flutterready: download failed: $BaseUrl/$Zip ($($_.Exception.Message)). Is $Version a published release? See $RepoUrl/releases"
        }
        Invoke-WebRequest -Uri "$BaseUrl/SHA256SUMS" -OutFile $SumsPath -UseBasicParsing

        # Lines are "<hash>  <name>" (or "<hash> *<name>" in binary mode).
        $Expected = $null
        foreach ($Line in Get-Content -Path $SumsPath) {
            $Fields = $Line.Trim() -split '\s+'
            if ($Fields.Count -eq 2 -and $Fields[1].TrimStart('*') -eq $Zip) {
                $Expected = $Fields[0]
                break
            }
        }
        if (-not $Expected) { throw "flutterready: $Zip is not listed in SHA256SUMS" }
        if ($Expected -notmatch '^[0-9A-Fa-f]{64}$') { throw "flutterready: SHA256SUMS has an invalid hash for ${Zip}: $Expected" }
        $Actual = (Get-FileHash -Path $ZipPath -Algorithm SHA256).Hash
        if ($Actual -ne $Expected) {   # -ne ignores case
            throw "flutterready: checksum mismatch for ${Zip}: expected $Expected, got $Actual. Nothing was installed."
        }
        Say "checksum OK ($($Actual.ToLowerInvariant()))"

        Expand-Archive -Path $ZipPath -DestinationPath $Temp -Force
        $NewExe = Join-Path (Join-Path $Temp $Name) 'ready.exe'
        if (-not (Test-Path -LiteralPath $NewExe -PathType Leaf)) {
            throw "flutterready: $Zip does not contain $Name\ready.exe"
        }

        New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
        $InstallDir = (Resolve-Path -LiteralPath $InstallDir).ProviderPath
        $Exe = Join-Path $InstallDir 'ready.exe'
        $OldExe = "$Exe.old"
        # Windows cannot overwrite a running .exe but can rename it: move the
        # old one aside first, then remove it if nothing is using it.
        if (Test-Path -LiteralPath $OldExe) { Remove-Item -LiteralPath $OldExe -Force -ErrorAction SilentlyContinue }
        if (Test-Path -LiteralPath $Exe) { Move-Item -LiteralPath $Exe -Destination $OldExe -Force }
        Copy-Item -LiteralPath $NewExe -Destination $Exe
        if (Test-Path -LiteralPath $OldExe) { Remove-Item -LiteralPath $OldExe -Force -ErrorAction SilentlyContinue }
        if (-not $OnWindows) { & chmod 755 $Exe }   # test mode on macOS or Linux only
    } finally {
        Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue
    }

    # User PATH, in the registry (HKCU\Environment). Read the raw value so
    # entries such as %USERPROFILE%\bin stay unexpanded, and write it back as
    # REG_EXPAND_SZ: [Environment]::SetEnvironmentVariable would store a plain
    # REG_SZ and break such entries. Entries are compared expanded, without a
    # trailing backslash and without case.
    if ($OnWindows) {
        $Key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
        try {
            $UserPath = [string] $Key.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
            $Entries = @($UserPath -split ';' | Where-Object { $_ } |
                ForEach-Object { [Environment]::ExpandEnvironmentVariables($_).TrimEnd('\') })
            $Added = $false
            if ($Entries -notcontains $InstallDir.TrimEnd('\')) {
                if ($UserPath -and -not $UserPath.EndsWith(';')) { $UserPath += ';' }
                $Key.SetValue('Path', $UserPath + $InstallDir, [Microsoft.Win32.RegistryValueKind]::ExpandString)
                $Added = $true
            }
        } finally {
            $Key.Close()
        }
        if ($Added) {
            # Tell Explorer and new terminals that the environment changed.
            # .NET sends that notice (WM_SETTINGCHANGE) each time it sets a
            # user variable, so set and remove a throwaway one.
            [Environment]::SetEnvironmentVariable('FLUTTERREADY_PATH_CHANGED', '1', 'User')
            [Environment]::SetEnvironmentVariable('FLUTTERREADY_PATH_CHANGED', $null, 'User')
            Say "added $InstallDir to your user PATH"
        } else {
            Say "$InstallDir is already on your user PATH"
        }
    } else {
        Warn 'test mode outside Windows: the user PATH is not changed'
    }
    # $env:PATH, not $env:Path: names are case-sensitive outside Windows.
    $SessionEntries = @("$env:PATH" -split [IO.Path]::PathSeparator | ForEach-Object { $_.TrimEnd('\') })
    if ($SessionEntries -notcontains $InstallDir.TrimEnd('\')) {
        $env:PATH = $InstallDir + [IO.Path]::PathSeparator + $env:PATH
    }

    $Installed = & $Exe --version
    if ($LASTEXITCODE -ne 0) { throw "flutterready: $Exe was installed but does not run" }
    Say "installed $Installed at $Exe"
    Say 'open a new terminal so that other windows see the new PATH, then run: ready scan'
}
