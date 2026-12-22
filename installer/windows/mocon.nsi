Unicode true
SetCompressor /SOLID lzma
ManifestDPIAware true
ManifestSupportedOS Win10
RequestExecutionLevel user

!include "LogicLib.nsh"
!ifdef NSIS_INCLUDE_NEW
    !include "${NSIS_INCLUDE_NEW}\WinVer.nsh"
!else
    !include "WinVer.nsh"
!endif
!include "x64.nsh"
!include "FileFunc.nsh"
!include "WinMessages.nsh"
!include "nsProcess.nsh"

!define PUBLISHER "orca-zhang"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Mocon"

!define INSTALL_PAGE_CONFIG 0
!define INSTALL_PAGE_PROCESSING 1
!define INSTALL_PAGE_FINISH 2
!define INSTALL_PAGE_UNISTCONFIG 3
!define INSTALL_PAGE_UNISTPROCESSING 4
!define INSTALL_PAGE_UNISTFINISH 5

Name "Mocon"
OutFile "${SETUP_EXE}"
InstallDir "$LOCALAPPDATA\Programs\Mocon"

!ifdef SIGN_TOOL
    !uninstfinalize '"${SIGN_TOOL}" ${SIGN_ARGS} "%1"' = 0
    !uninstfinalize '"${SIGN_TOOL}" ${VERIFY_SIGN_ARGS} "%1"' = 0
!endif

Icon "..\..\crates\mocon\assets\mocon.ico"
UninstallIcon "..\..\crates\mocon\assets\mocon.ico"

VIProductVersion "${FILE_VERSION}"
VIAddVersionKey "ProductName" "Mocon"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "Mocon Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "CompanyName" "${PUBLISHER}"
VIAddVersionKey "LegalCopyright" "Copyright (c) 2026 agentex-ai"

Var ExistingInstall
Var hInstallDlg
Var hInstallSubDlg
Var InstallState
Var InstallError

Page custom DUIPage
Page instfiles
UninstPage custom un.DUIPage
UninstPage instfiles

LoadLanguageFile "${NSISDIR}\Contrib\Language files\English.nlf"
LoadLanguageFile "${NSISDIR}\Contrib\Language files\SimpChinese.nlf"

LangString UnsupportedWindows ${LANG_ENGLISH} "Mocon requires Windows 10 or later with support for x64 apps."
LangString UnsupportedWindows ${LANG_SIMPCHINESE} "Mocon 需要支持 x64 应用的 Windows 10 或更高版本。"
LangString SetupWriteFailed ${LANG_ENGLISH} "Setup could not write all required files or settings. Close Mocon and try again."
LangString SetupWriteFailed ${LANG_SIMPCHINESE} "无法写入全部安装文件或设置。请退出 Mocon 后重试。"
LangString UninstallFailed ${LANG_ENGLISH} "Mocon could not be fully removed. Close Mocon and try again."
LangString UninstallFailed ${LANG_SIMPCHINESE} "无法完整卸载 Mocon。请退出 Mocon 后重试。"

Function .onInit
    ${IfNot} ${AtLeastWin10}
    ${OrIfNot} ${RunningX64}
        MessageBox MB_OK|MB_ICONSTOP "$(UnsupportedWindows)" /SD IDOK
        Abort
    ${EndIf}
    ReadRegStr $ExistingInstall HKCU "${UNINSTALL_KEY}" "InstallLocation"
    ${If} $ExistingInstall != ""
        StrCpy $INSTDIR $ExistingInstall
    ${EndIf}
FunctionEnd

Function UpdateDiskSpaceLabel
    ${GetRoot} "$INSTDIR" $R3
    ${DriveSpace} "$R3\" "/D=F /S=M" $R0
    ${If} $R0 == ""
        nsNiuniuSkin::SetControlAttribute $hInstallDlg "local_space" "text" "路径无效 / Invalid path"
        nsNiuniuSkin::SetControlAttribute $hInstallDlg "local_space" "textcolor" "#FFFF0000"
        nsNiuniuSkin::SetControlAttribute $hInstallDlg "btnInstall" "enabled" "false"
        Return
    ${EndIf}

    nsNiuniuSkin::SetControlAttribute $hInstallDlg "local_space" "textcolor" "#FF999999"
    ${If} $R0 > 1024
        IntOp $R1 $R0 % 1024
        IntOp $R1 $R1 / 100
        IntOp $R2 $R0 / 1024
        nsNiuniuSkin::SetControlAttribute $hInstallDlg "local_space" "text" "可用空间 / Free: $R2.$R1 GB"
    ${Else}
        nsNiuniuSkin::SetControlAttribute $hInstallDlg "local_space" "text" "可用空间 / Free: $R0 MB"
    ${EndIf}

    nsNiuniuSkin::GetControlAttribute $hInstallDlg "chkAgree" "selected"
    Pop $0
    ${If} $0 == "1"
        nsNiuniuSkin::SetControlAttribute $hInstallDlg "btnInstall" "enabled" "true"
    ${Else}
        nsNiuniuSkin::SetControlAttribute $hInstallDlg "btnInstall" "enabled" "false"
    ${EndIf}
FunctionEnd

Function DUIPage
    StrCpy $InstallState "0"
    InitPluginsDir
    SetOutPath "$PLUGINSDIR"
    File /oname=EULA-ui.txt "${EULA_UI_TXT}"
    File /oname=skin.zip "${SKIN_ZIP}"
    File /oname=logo.ico "..\..\crates\mocon\assets\mocon.ico"
    nsNiuniuSkin::InitSkinPage "$PLUGINSDIR\" "EULA-ui.txt"
    Pop $hInstallDlg

    nsNiuniuSkin::SetControlAttribute $hInstallDlg "editDir" "text" "$INSTDIR"
    ${If} $ExistingInstall != ""
        nsNiuniuSkin::SetControlAttribute $hInstallDlg "editDir" "enabled" "false"
        nsNiuniuSkin::SetControlAttribute $hInstallDlg "btnSelectDir" "enabled" "false"
    ${EndIf}
    Call UpdateDiskSpaceLabel

    nsNiuniuSkin::SetWindowTile $hInstallDlg "Mocon Setup"
    nsNiuniuSkin::ShowPageItem $hInstallDlg "wizardTab" ${INSTALL_PAGE_CONFIG}
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "licensename" "text" "Mocon 最终用户许可协议 (EULA)"

    Call BindUIControls
    nsNiuniuSkin::ShowPage 0
FunctionEnd

Function BindUIControls
    GetFunctionAddress $0 OnExitDUISetup
    nsNiuniuSkin::BindCallBack $hInstallDlg "btnClose" $0

    GetFunctionAddress $0 OnBtnMin
    nsNiuniuSkin::BindCallBack $hInstallDlg "btnFinishedMin" $0

    GetFunctionAddress $0 OnBtnLicenseClick
    nsNiuniuSkin::BindCallBack $hInstallDlg "btnAgreement" $0

    GetFunctionAddress $0 OnBtnShowConfig
    nsNiuniuSkin::BindCallBack $hInstallDlg "btnAgree" $0

    GetFunctionAddress $0 OnBtnSelectDir
    nsNiuniuSkin::BindCallBack $hInstallDlg "btnSelectDir" $0

    GetFunctionAddress $0 OnBtnInstall
    nsNiuniuSkin::BindCallBack $hInstallDlg "btnInstall" $0

    GetFunctionAddress $0 OnFinished
    nsNiuniuSkin::BindCallBack $hInstallDlg "btnRun" $0

    GetFunctionAddress $0 OnCheckLicenseClick
    nsNiuniuSkin::BindCallBack $hInstallDlg "chkAgree" $0

    GetFunctionAddress $0 OnBtnShowMore
    nsNiuniuSkin::BindCallBack $hInstallDlg "btnShowMore" $0

    GetFunctionAddress $0 OnBtnHideMore
    nsNiuniuSkin::BindCallBack $hInstallDlg "btnHideMore" $0

    GetFunctionAddress $0 OnExitDUISetup
    nsNiuniuSkin::BindCallBack $hInstallDlg "syscommandclose" $0

    GetFunctionAddress $0 OnRichEditTextChange
    nsNiuniuSkin::BindCallBack $hInstallDlg "editDir" $0
FunctionEnd

Function OnRichEditTextChange
    nsNiuniuSkin::GetControlAttribute $hInstallDlg "editDir" "text"
    Pop $0
    ${If} $0 != ""
        StrCpy $INSTDIR "$0"
    ${EndIf}
    Call UpdateDiskSpaceLabel
FunctionEnd

Function OnCheckLicenseClick
    nsNiuniuSkin::GetControlAttribute $hInstallDlg "chkAgree" "selected"
    Pop $0
    ${If} $0 == "0"
        nsNiuniuSkin::SetControlAttribute $hInstallDlg "btnInstall" "enabled" "true"
    ${Else}
        nsNiuniuSkin::SetControlAttribute $hInstallDlg "btnInstall" "enabled" "false"
    ${EndIf}
FunctionEnd

Function OnBtnLicenseClick
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "licenseshow" "visible" "true"
    nsNiuniuSkin::GetControlAttribute $hInstallDlg "moreconfiginfo" "visible"
    Pop $0
    ${If} $0 == "0"
        nsNiuniuSkin::SetControlAttribute $hInstallDlg "licenseshow" "pos" "5,35,475,385"
        nsNiuniuSkin::SetControlAttribute $hInstallDlg "editLicense" "height" "270"
    ${Else}
        nsNiuniuSkin::SetControlAttribute $hInstallDlg "licenseshow" "pos" "5,35,475,495"
        nsNiuniuSkin::SetControlAttribute $hInstallDlg "editLicense" "height" "375"
    ${EndIf}
FunctionEnd

Function OnBtnShowConfig
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "licenseshow" "visible" "false"
FunctionEnd

Function ShowMsgBox
    nsNiuniuSkin::InitSkinSubPage "msgBox.xml" "btnOK" "btnCancel,btnClose"
    Pop $hInstallSubDlg
    nsNiuniuSkin::SetControlAttribute $hInstallSubDlg "lblTitle" "text" "提示 / Notice"
    nsNiuniuSkin::SetControlAttribute $hInstallSubDlg "lblMsg" "text" "$R8"
    ${If} "$R7" == "1"
        nsNiuniuSkin::SetControlAttribute $hInstallSubDlg "hlCancel" "visible" "true"
    ${EndIf}
    nsNiuniuSkin::ShowSkinSubPage 0
FunctionEnd

Function InstallPayload
    StrCpy $InstallError "0"
    ClearErrors
    SetOutPath "$INSTDIR"
    File /oname=mocon.exe "${MOCON_EXE}"
    IfErrors payload_failed
    File "${WEBVIEW_LOADER}"
    IfErrors payload_failed
    File /oname=LICENSE.txt "..\..\LICENSE"
    File "EULA.txt"
    WriteUninstaller "$INSTDIR\Uninstall-Mocon.exe"
    IfErrors payload_failed
    CreateShortCut "$SMPROGRAMS\Mocon.lnk" "$INSTDIR\mocon.exe"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "Mocon"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\mocon.exe"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "${PUBLISHER}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall-Mocon.exe"'
    WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall-Mocon.exe" /S'
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
    IfErrors payload_failed
    Return
payload_failed:
    StrCpy $InstallError "1"
FunctionEnd

Function InstallWorker
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "slrProgress" "value" "25"
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "progress_pos" "text" "25%"
    Call InstallPayload
    ${If} $InstallError == "0"
        nsNiuniuSkin::SetControlAttribute $hInstallDlg "slrProgress" "value" "100"
        nsNiuniuSkin::SetControlAttribute $hInstallDlg "progress_pos" "text" "100%"
    ${EndIf}
FunctionEnd

Function OnBtnInstall
    nsNiuniuSkin::GetControlAttribute $hInstallDlg "chkAgree" "selected"
    Pop $0
    ${If} $0 == "0"
        Return
    ${EndIf}

    nsProcess::_FindProcess "mocon.exe"
    Pop $R0
    ${If} $R0 == 0
        StrCpy $R8 "Mocon 正在运行，请先退出后再试。$\nMocon is running, please close it and try again."
        StrCpy $R7 "0"
        Call ShowMsgBox
        Return
    ${EndIf}

    nsNiuniuSkin::GetControlAttribute $hInstallDlg "editDir" "text"
    Pop $0
    ${If} $0 == ""
        Return
    ${EndIf}
    StrCpy $INSTDIR "$0"

    nsNiuniuSkin::SetWindowSize $hInstallDlg 480 390
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "btnClose" "enabled" "false"
    nsNiuniuSkin::ShowPageItem $hInstallDlg "wizardTab" ${INSTALL_PAGE_PROCESSING}
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "slrProgress" "min" "0"
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "slrProgress" "max" "100"

    GetFunctionAddress $0 InstallWorker
    BgWorker::CallAndWait

    nsNiuniuSkin::SetControlAttribute $hInstallDlg "btnClose" "enabled" "true"
    ${If} $InstallError != "0"
        StrCpy $R8 "$(SetupWriteFailed)"
        StrCpy $R7 "0"
        Call ShowMsgBox
        nsNiuniuSkin::ShowPageItem $hInstallDlg "wizardTab" ${INSTALL_PAGE_CONFIG}
        Return
    ${EndIf}

    StrCpy $InstallState "1"
    nsNiuniuSkin::ShowPageItem $hInstallDlg "wizardTab" ${INSTALL_PAGE_FINISH}
FunctionEnd

Function OnExitDUISetup
    ${If} $InstallState == "0"
        StrCpy $R8 "确定要退出 Mocon 安装程序吗？$\nAre you sure you want to exit Mocon Setup?"
        StrCpy $R7 "1"
        Call ShowMsgBox
        Pop $0
        ${If} $0 == 0
            Return
        ${EndIf}
    ${EndIf}
    nsNiuniuSkin::ExitDUISetup
FunctionEnd

Function OnBtnMin
    SendMessage $hInstallDlg ${WM_SYSCOMMAND} 0xF020 0
FunctionEnd

Function OnFinished
    Exec "$INSTDIR\mocon.exe"
    nsNiuniuSkin::ExitDUISetup
FunctionEnd

Function OnBtnSelectDir
    nsDialogs::SelectFolderDialog "选择安装目录 / Select Install Folder" "$INSTDIR"
    Pop $0
    ${Unless} "$0" == "error"
        ${If} "$0" != ""
            nsNiuniuSkin::SetControlAttribute $hInstallDlg "editDir" "text" "$0\Mocon"
        ${EndIf}
    ${EndUnless}
FunctionEnd

Function StepHeightSizeAsc
    ${ForEach} $R0 390 500 + 10
        nsNiuniuSkin::SetWindowSize $hInstallDlg 480 $R0
        Sleep 5
    ${Next}
FunctionEnd

Function StepHeightSizeDsc
    ${ForEach} $R0 500 390 - 10
        nsNiuniuSkin::SetWindowSize $hInstallDlg 480 $R0
        Sleep 5
    ${Next}
FunctionEnd

Function OnBtnShowMore
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "btnShowMore" "enabled" "false"
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "btnHideMore" "enabled" "false"
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "moreconfiginfo" "visible" "true"
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "btnHideMore" "visible" "true"
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "btnShowMore" "visible" "false"
    GetFunctionAddress $0 StepHeightSizeAsc
    BgWorker::CallAndWait
    nsNiuniuSkin::SetWindowSize $hInstallDlg 480 500
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "btnShowMore" "enabled" "true"
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "btnHideMore" "enabled" "true"
FunctionEnd

Function OnBtnHideMore
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "btnShowMore" "enabled" "false"
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "btnHideMore" "enabled" "false"
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "moreconfiginfo" "visible" "false"
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "btnHideMore" "visible" "false"
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "btnShowMore" "visible" "true"
    GetFunctionAddress $0 StepHeightSizeDsc
    BgWorker::CallAndWait
    nsNiuniuSkin::SetWindowSize $hInstallDlg 480 390
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "btnShowMore" "enabled" "true"
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "btnHideMore" "enabled" "true"
FunctionEnd

Section "Mocon"
    ${If} ${Silent}
        Call InstallPayload
        ${If} $InstallError != "0"
            MessageBox MB_OK|MB_ICONSTOP "$(SetupWriteFailed)" /SD IDOK
            SetErrorLevel 1
            Abort
        ${EndIf}
    ${EndIf}
SectionEnd

Function un.DUIPage
    StrCpy $InstallState "0"
    InitPluginsDir
    SetOutPath "$PLUGINSDIR"
    File /oname=skin.zip "${SKIN_ZIP}"
    File /oname=logo.ico "..\..\crates\mocon\assets\mocon.ico"
    nsNiuniuSkin::InitSkinPage "$PLUGINSDIR\" ""
    Pop $hInstallDlg
    nsNiuniuSkin::ShowPageItem $hInstallDlg "wizardTab" ${INSTALL_PAGE_UNISTCONFIG}
    nsNiuniuSkin::SetWindowTile $hInstallDlg "Mocon Uninstall"
    nsNiuniuSkin::SetWindowSize $hInstallDlg 480 390

    GetFunctionAddress $0 un.ExitDUISetup
    nsNiuniuSkin::BindCallBack $hInstallDlg "btnUninstalled" $0
    nsNiuniuSkin::BindCallBack $hInstallDlg "btnClose" $0
    GetFunctionAddress $0 un.OnBtnMin
    nsNiuniuSkin::BindCallBack $hInstallDlg "btnFinishedMin" $0
    GetFunctionAddress $0 un.onUninstall
    nsNiuniuSkin::BindCallBack $hInstallDlg "btnUnInstall" $0

    nsNiuniuSkin::ShowPage 0
FunctionEnd

Function un.OnBtnMin
    SendMessage $hInstallDlg ${WM_SYSCOMMAND} 0xF020 0
FunctionEnd

Function un.ShowMsgBox
    nsNiuniuSkin::InitSkinSubPage "msgBox.xml" "btnOK" "btnCancel,btnClose"
    Pop $hInstallSubDlg
    nsNiuniuSkin::SetControlAttribute $hInstallSubDlg "lblTitle" "text" "提示 / Notice"
    nsNiuniuSkin::SetControlAttribute $hInstallSubDlg "lblMsg" "text" "$R8"
    nsNiuniuSkin::ShowSkinSubPage 0
FunctionEnd

Function un.ExitDUISetup
    nsNiuniuSkin::ExitDUISetup
FunctionEnd

Function un.UninstallPayload
    ; Remove only named files so other content in a custom directory survives.
    StrCpy $InstallError "0"
    ClearErrors
    Delete "$INSTDIR\mocon.exe"
    IfErrors un_payload_failed
    Delete "$INSTDIR\WebView2Loader.dll"
    Delete "$INSTDIR\LICENSE.txt"
    Delete "$INSTDIR\EULA.txt"
    Delete "$SMPROGRAMS\Mocon.lnk"
    IfErrors un_payload_failed
    DeleteRegKey HKCU "${UNINSTALL_KEY}"
    IfErrors un_payload_failed
    Delete "$INSTDIR\Uninstall-Mocon.exe"
    SetOutPath "$TEMP"
    RMDir "$INSTDIR"
    Return
un_payload_failed:
    StrCpy $InstallError "1"
FunctionEnd

Function un.RemoveFiles
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "slrUnInstProgress" "value" "40"
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "un_progress_pos" "text" "40%"
    Call un.UninstallPayload
    ${If} $InstallError == "0"
        nsNiuniuSkin::SetControlAttribute $hInstallDlg "slrUnInstProgress" "value" "100"
        nsNiuniuSkin::SetControlAttribute $hInstallDlg "un_progress_pos" "text" "100%"
    ${EndIf}
FunctionEnd

Function un.onUninstall
    nsProcess::_FindProcess "mocon.exe"
    Pop $R0
    ${If} $R0 == 0
        StrCpy $R8 "Mocon 正在运行，请先退出后再试。$\nMocon is running, please close it and try again."
        Call un.ShowMsgBox
        Return
    ${EndIf}

    nsNiuniuSkin::SetControlAttribute $hInstallDlg "btnClose" "enabled" "false"
    nsNiuniuSkin::ShowPageItem $hInstallDlg "wizardTab" ${INSTALL_PAGE_UNISTPROCESSING}
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "slrUnInstProgress" "min" "0"
    nsNiuniuSkin::SetControlAttribute $hInstallDlg "slrUnInstProgress" "max" "100"

    GetFunctionAddress $0 un.RemoveFiles
    BgWorker::CallAndWait

    nsNiuniuSkin::SetControlAttribute $hInstallDlg "btnClose" "enabled" "true"
    ${If} $InstallError != "0"
        StrCpy $R8 "$(UninstallFailed)"
        Call un.ShowMsgBox
        nsNiuniuSkin::ShowPageItem $hInstallDlg "wizardTab" ${INSTALL_PAGE_UNISTCONFIG}
        Return
    ${EndIf}

    StrCpy $InstallState "1"
    nsNiuniuSkin::ShowPageItem $hInstallDlg "wizardTab" ${INSTALL_PAGE_UNISTFINISH}
FunctionEnd

Section "Uninstall"
    ${If} ${Silent}
        Call un.UninstallPayload
        ${If} $InstallError != "0"
            MessageBox MB_OK|MB_ICONSTOP "$(UninstallFailed)" /SD IDOK
            SetErrorLevel 1
            Abort
        ${EndIf}
    ${EndIf}
SectionEnd
