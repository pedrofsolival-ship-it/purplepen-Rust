; Guião do instalador do Purple Pen em Rust (lote 6.2 da fase 6).
; Inspirado no PurplePen.iss do instalador original em C# (src/InnoSetup), sem a dependencia do .NET.
; Compilar (as saídas ficam fora do git):
;   ISCC.exe instalador\PurplePen-rs.iss
;   (Inno Setup 6; com outra pasta de compilação: ISCC.exe /DExeDir=<pasta do purple-pen.exe> instalador\PurplePen-rs.iss)
; Caminhos relativos a esta pasta (instalador). Pré-requisitos: cargo build --release -p pp-app e o pdfium.dll
; (PDFium chromium/8100) em vendor\pdfium\win-x64\pdfium.dll, que não vem no repositório (ver README.md).
; Assinatura digital: fora do âmbito (sem certificado).

#define MyAppName "Purple Pen (Rust)"
#define MyAppVersion "0.2.1"
#define MyAppPublisher "Purple Pen Software"
#define MyAppURL "http://purple-pen.org"
#define MyAppExeName "purple-pen.exe"
#define MyProgId "PurplePen.Rust.PurplePenEvent"
#ifndef ExeDir
  #define ExeDir "..\target\release"
#endif
#define FontsDir "..\assets\fonts"
#define SamplesDir "..\assets\Samples"
#define IconFile "..\assets\AppIcon\PurplePen.ico"

[Setup]
; AppId proprio: distinto do do instalador C# (não substitui nem desinstala o Purple Pen C#).
AppId={{8B1E5A52-3D0C-4F37-9C47-6A2E7D91B0F4}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
UninstallDisplayName={#MyAppName}
UninstallDisplayIcon={app}\PurplePen.ico
VersionInfoVersion={#MyAppVersion}
; Sem administrador por omissao (instalação por utilizador); o utilizador pode escolher instalar para todos.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
DefaultDirName={autopf}\Purple Pen Rust
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
OutputDir=saida
OutputBaseFilename=purplepen-rs-setup-{#MyAppVersion}
Compression=lzma2
SolidCompression=yes
ChangesAssociations=yes
LicenseFile=..\LICENSE
MinVersion=10.0
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern

[Languages]
Name: "portuguese"; MessagesFile: "compiler:Languages\Portuguese.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
; Ambas desligadas por omissao: a associação dos .ppen não pode tirar o ficheiro ao Purple Pen C#.
Name: "associarppen"; Description: "Associar os ficheiros .ppen ao Purple Pen (Rust)"; GroupDescription: "Associações:"; Flags: unchecked
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#ExeDir}\purple-pen.exe"; DestDir: "{app}"; Flags: ignoreversion
; Lida em tempo de execução a partir da pasta do executável (pp-pdf, raster.rs).
Source: "..\vendor\pdfium\win-x64\pdfium.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#IconFile}"; DestDir: "{app}"; Flags: ignoreversion
; Tipos de letra dos símbolos do mapa: lidos de {app}\fonts (servicos.rs); sem eles o programa não arranca.
Source: "{#FontsDir}\*.ttf"; DestDir: "{app}\fonts"; Flags: ignoreversion
Source: "{#FontsDir}\*.otf"; DestDir: "{app}\fonts"; Flags: ignoreversion
Source: "{#FontsDir}\LICENSE.txt"; DestDir: "{app}\fonts"; Flags: ignoreversion
; Evento de exemplo: {app}\Samples\Sample Event.ppen (initial_screen.rs).
Source: "{#SamplesDir}\*"; DestDir: "{app}\Samples"; Flags: ignoreversion recursesubdirs createallsubdirs
; Licença e avisos de terceiros.
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\THIRD-PARTY-NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\crates\pp-ui\assets\fonts\OFL.txt"; DestDir: "{app}\fonts"; DestName: "OFL-Inter-SourceSans3.txt"; Flags: ignoreversion
Source: "{#FontsDir}\GUST-FONT-LICENSE.txt"; DestDir: "{app}\fonts"; Flags: ignoreversion
Source: "..\licenses\*.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion
; Nota: symbols.xml, imagens da barra de ferramentas e ícone da janela estao embutidos no executável.

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\PurplePen.ico"
Name: "{group}\Desinstalar {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\PurplePen.ico"; Tasks: desktopicon

[Registry]
; Associação (so com a tarefa «associarppen»). HKA = HKCU em instalação por utilizador, HKLM para todos.
Root: HKA; Subkey: "Software\Classes\.ppen"; ValueType: string; ValueData: "{#MyProgId}"; Flags: uninsdeletevalue; Tasks: associarppen
Root: HKA; Subkey: "Software\Classes\{#MyProgId}"; ValueType: string; ValueData: "Purple Pen Event File"; Flags: uninsdeletekey; Tasks: associarppen
Root: HKA; Subkey: "Software\Classes\{#MyProgId}\DefaultIcon"; ValueType: string; ValueData: "{app}\PurplePen.ico"; Flags: uninsdeletekey; Tasks: associarppen
Root: HKA; Subkey: "Software\Classes\{#MyProgId}\Shell\Open\Command"; ValueType: string; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Flags: uninsdeletekey; Tasks: associarppen

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
; A atualização automática do programa corre este instalador com /SILENT: o programa volta a abrir no fim,
; como o utilizador original (não como administrador).
Filename: "{app}\{#MyAppExeName}"; Flags: nowait runasoriginaluser; Check: WizardSilent
