; Instalador para el usuario actual: no pide administrador. Lo compila paquete\preparar.ps1.
#ifndef Version
  #error Falta /DVersion
#endif

[Setup]
AppId={{6C1B7E52-3D0F-4B8E-9A57-5E2E0D6A41C3}
AppName=Sereno
AppVersion={#Version}
AppPublisher=GabinoTechOs
AppPublisherURL=https://github.com/GabinoTechOs/sereno
AppSupportURL=https://github.com/GabinoTechOs/sereno/issues
VersionInfoVersion={#Version}
DefaultDirName={localappdata}\Programs\Sereno
DisableProgramGroupPage=yes
DisableDirPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.22000
WizardStyle=modern
UninstallDisplayIcon={app}\Sereno.exe
OutputBaseFilename=Sereno-{#Version}-instalador
Compression=lzma2
SolidCompression=yes
; De cerrarlo se encarga el propio programa: así se cierra también la parte que escucha el teclado.
CloseApplications=no
ShowLanguageDialog=auto

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
Name: "pt"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
#ifexist AddBackslash(CompilerPath) + "Languages\ChineseSimplified.isl"
Name: "zh"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"
#endif

[CustomMessages]
Volver=You turned on some tweaks in Sereno.%n%nPut Windows back as it was before? Windows may ask for administrator permission.
es.Volver=Encendiste algunas mejoras en Sereno.%n%n¿Dejo Windows como estaba antes? Puede que Windows te pida permiso de administrador.
fr.Volver=Vous avez activé des améliorations dans Sereno.%n%nRemettre Windows comme avant ? Windows peut demander l'autorisation de l'administrateur.
pt.Volver=Você ligou algumas melhorias no Sereno.%n%nDeixar o Windows como estava antes? O Windows pode pedir permissão de administrador.
ru.Volver=Вы включили некоторые улучшения в Sereno.%n%nВернуть Windows как было? Windows может запросить права администратора.
de.Volver=Du hast in Sereno Verbesserungen eingeschaltet.%n%nWindows wieder wie vorher einstellen? Windows fragt eventuell nach Administratorrechten.
NoVuelto=Some tweaks could not be put back. Their previous values stay in:%n%1%n%nInstall Sereno again in the same place to undo them.
es.NoVuelto=Algunas mejoras no se han podido deshacer. Cómo estaba todo queda apuntado en:%n%1%n%nSi vuelves a instalar Sereno, podrás deshacerlas.
fr.NoVuelto=Certaines améliorations n'ont pas pu être annulées. Les valeurs d'avant restent dans :%n%1%n%nRéinstallez Sereno pour les annuler.
pt.NoVuelto=Algumas melhorias não puderam ser desfeitas. Os valores de antes ficam em:%n%1%n%nInstale o Sereno de novo para desfazê-las.
ru.NoVuelto=Некоторые улучшения не удалось отменить. Прежние значения сохранены в:%n%1%n%nУстановите Sereno снова, чтобы их отменить.
de.NoVuelto=Einige Verbesserungen konnten nicht zurückgesetzt werden. Die alten Werte bleiben in:%n%1%n%nInstalliere Sereno erneut, um sie zurückzusetzen.
#ifexist AddBackslash(CompilerPath) + "Languages\ChineseSimplified.isl"
zh.Volver=你在 Sereno 中启用了一些改进。%n%n要把 Windows 恢复原样吗？Windows 可能会请求管理员权限。
zh.NoVuelto=有些改进无法撤销。原来的值保存在：%n%1%n%n重新安装 Sereno 即可撤销。
#endif

[Tasks]
Name: "escritorio"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#Origen}\Sereno.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Origen}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Origen}\PRIVACIDAD.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Origen}\LICENCIAS-BIBLIOTECAS.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Sereno"; Filename: "{app}\Sereno.exe"
Name: "{autodesktop}\Sereno"; Filename: "{app}\Sereno.exe"; Tasks: escritorio

[Run]
; Si ya abría con Ctrl + Mayús + Esc o tenía el icono junto al reloj, al actualizar sigue igual.
Filename: "{app}\Sereno.exe"; Parameters: "--atajo"; Flags: nowait; Check: Tenia('Sereno')
Filename: "{app}\Sereno.exe"; Parameters: "--bandeja"; Flags: nowait; Check: Tenia('Sereno junto al reloj')
Filename: "{app}\Sereno.exe"; Description: "{cm:LaunchProgram,Sereno}"; Flags: nowait postinstall skipifsilent

[Code]
const
  Arranque = 'Software\Microsoft\Windows\CurrentVersion\Run';

function Tenia(Nombre: String): Boolean;
var
  Linea: String;
begin
  Result := RegQueryStringValue(HKCU, Arranque, Nombre, Linea) and (Pos(Lowercase(ExpandConstant('{app}\Sereno.exe')), Lowercase(Linea)) > 0);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  R: Integer;
begin
  Result := '';
  if FileExists(ExpandConstant('{app}\Sereno.exe')) then
  begin
    { Lo cierra la copia nueva, que sabe hacerlo aunque la instalada sea antigua. }
    ExtractTemporaryFile('Sereno.exe');
    Exec(ExpandConstant('{tmp}\Sereno.exe'), '--cerrar "' + ExpandConstant('{app}\Sereno.exe') + '"', '', SW_HIDE, ewWaitUntilTerminated, R);
  end;
end;

function HayMejoras: Boolean;
var
  T: AnsiString;
  S: String;
begin
  Result := False;
  if LoadStringFromFile(ExpandConstant('{app}\datos\mejoras.json'), T) then
  begin
    S := Trim(String(T));
    Result := (S <> '') and (S <> '{}');
  end;
end;

procedure CurUninstallStepChanged(Paso: TUninstallStep);
var
  R: Integer;
  Exe: String;
begin
  Exe := ExpandConstant('{app}\Sereno.exe');
  if Paso = usUninstall then
  begin
    Exec(Exe, '--quitar-atajo', '', SW_HIDE, ewWaitUntilTerminated, R);
    Exec(Exe, '--cerrar "' + Exe + '"', '', SW_HIDE, ewWaitUntilTerminated, R);
    if HayMejoras and not UninstallSilent then
      if MsgBox(CustomMessage('Volver'), mbConfirmation, MB_YESNO) = IDYES then
      begin
        Exec(Exe, '--deshacer', '', SW_HIDE, ewWaitUntilTerminated, R);
        if HayMejoras then
          MsgBox(FmtMessage(CustomMessage('NoVuelto'), [ExpandConstant('{app}\datos')]), mbError, MB_OK);
      end;
  end;
  { Si queda algo sin deshacer, el apunte de cómo estaba no se borra. }
  if (Paso = usPostUninstall) and not HayMejoras then
  begin
    DelTree(ExpandConstant('{app}\datos'), True, True, True);
    RemoveDir(ExpandConstant('{app}'));
  end;
end;
