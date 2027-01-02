; 【Windows安装】【安装定义】复用已验证的完整便携目录，以当前用户权限安装并清理所属启动项
#ifndef PackageDirectory
  #error PackageDirectory is required
#endif
#ifndef PackageVersion
  #error PackageVersion is required
#endif
#ifndef FileVersion
  #error FileVersion is required
#endif
#ifndef OutputDirectory
  #error OutputDirectory is required
#endif

[Setup]
AppId={code:InstallationId}
AppName=Mark Shot
AppVersion={#PackageVersion}
AppPublisher=Mark Shot
DefaultDirName={localappdata}\Programs\Mark Shot
DefaultGroupName=Mark Shot
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir={#OutputDirectory}
OutputBaseFilename=mark-shot-native-windows-x86_64-msvc-setup
VersionInfoVersion={#FileVersion}
UninstallDisplayIcon={app}\mark-shot.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
DisableProgramGroupPage=yes
UsePreviousLanguage=no
CloseApplications=yes
RestartApplications=no
SetupLogging=yes
ChangesEnvironment=yes

[Files]
Source: "{#PackageDirectory}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\Mark Shot"; Filename: "{app}\mark-shot.exe"; WorkingDir: "{app}"
Name: "{group}\Mark Shot Settings"; Filename: "{app}\mark-shot.exe"; Parameters: "--settings"; WorkingDir: "{app}"

[Run]
Filename: "{app}\mark-shot.exe"; Description: "Start Mark Shot"; Flags: nowait postinstall skipifsilent

[Code]
{ 【Windows安装】【安装身份】按 Param 返回稳定应用标识；测试参数指定隔离标识，避免覆盖现有安装记录 }
function InstallationId(Param: String): String;
var
  TestId: String;
begin
  Result := '{CBB2A8C1-08E0-4C78-AF9D-54CFF8D4C6AD}';
  TestId := ExpandConstant('{param:MarkShotPackageTest|}');
  if TestId <> '' then
    Result := Result + '-PackageTest-' + TestId;
end;

{ 【Windows安装】【路径项】按 Entry 返回用于比较的目录文本，忽略大小写、引号和末尾反斜杠 }
function NormalizedPathEntry(const Entry: String): String;
begin
  Result := Lowercase(Trim(RemoveQuotes(Trim(Entry))));
  while (Length(Result) > 1) and (Result[Length(Result)] = '\') do
    Delete(Result, Length(Result), 1);
end;

{ 【Windows安装】【用户PATH】按 Directory 与 Add 增删当前用户 Path 中的本安装目录，保留其他项 }
procedure UpdateUserPath(const Directory: String; Add: Boolean);
var
  PathData: String;
  Rest: String;
  Item: String;
  Target: String;
  Updated: String;
  Found: Boolean;
  Kept: Boolean;
begin
  Target := NormalizedPathEntry(Directory);
  Found := False;
  Kept := False;
  Updated := '';
  if RegQueryStringValue(HKCU, 'Environment', 'Path', PathData) then
  begin
    Rest := PathData;
    while Rest <> '' do
    begin
      Item := Copy(Rest, 1, Pos(';', Rest + ';') - 1);
      Delete(Rest, 1, Length(Item) + 1);
      if NormalizedPathEntry(Item) = Target then
      begin
        Found := True;
        { 1. 【Windows安装】【重复项】安装时已有该项则保留首个，卸载时全部移除 }
        if Add and not Kept then
        begin
          if Updated <> '' then
            Updated := Updated + ';';
          Updated := Updated + Item;
          Kept := True;
        end;
      end
      else if Item <> '' then
      begin
        if Updated <> '' then
          Updated := Updated + ';';
        Updated := Updated + Item;
      end;
    end;
  end;
  if Add then
  begin
    if Found then
      exit;
    if Updated <> '' then
      Updated := Updated + ';';
    Updated := Updated + Directory;
  end
  else if not Found then
    exit;
  { 1. 【Windows安装】【变量保留】Path 可能包含 %VAR% 项，写回 REG_EXPAND_SZ 保持其展开语义 }
  RegWriteExpandStringValue(HKCU, 'Environment', 'Path', Updated);
end;

{ 【Windows安装】【命令入口】安装完成后把安装目录追加到当前用户 Path，供终端直接运行 mark-shot }
procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
    UpdateUserPath(ExpandConstant('{app}'), True);
end;

{ 【Windows安装】【卸载清理】按卸载阶段删除指向本安装目录的启动值，无返回值，保留其他程序位置的注册 }
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  StartupCommand: String;
  InstalledCommand: String;
begin
  if CurUninstallStep = usUninstall then
  begin
    { 1. 【Windows安装】【路径归属】只删除当前安装程序拥有的 MarkShot 启动值 }
    InstalledCommand := '"' + ExpandConstant('{app}\mark-shot.exe') + '"';
    if RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run',
      'MarkShot', StartupCommand) then
    begin
      if Pos(Lowercase(InstalledCommand), Lowercase(StartupCommand)) = 1 then
        RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'MarkShot');
    end;
    { 2. 【Windows安装】【命令清理】删除本安装目录的 Path 项，保留其他项和变量引用 }
    UpdateUserPath(ExpandConstant('{app}'), False);
  end;
end;
