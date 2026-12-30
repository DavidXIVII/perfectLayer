; This hook is included before Tauri's WebView2 installation section.
!define COMPANIONIO_WEBVIEW2_CLIENT "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
Section "-CompanionIO WebView2 consent"
  Push $0
  ${If} ${RunningX64}
    ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\${COMPANIONIO_WEBVIEW2_CLIENT}" "pv"
  ${Else}
    ReadRegStr $0 HKLM "SOFTWARE\Microsoft\EdgeUpdate\Clients\${COMPANIONIO_WEBVIEW2_CLIENT}" "pv"
  ${EndIf}
  ${If} $0 == ""
    ReadRegStr $0 HKCU "SOFTWARE\Microsoft\EdgeUpdate\Clients\${COMPANIONIO_WEBVIEW2_CLIENT}" "pv"
  ${EndIf}
  StrCmp $0 "" 0 ready
  IfSilent ready
  MessageBox MB_ICONQUESTION|MB_YESNO|MB_DEFBUTTON2 "CompanionIO requires Microsoft Edge WebView2. Install the included WebView2 Runtime now?" IDYES ready
  DetailPrint "CompanionIO needs WebView2 before it can be installed."
  Pop $0
  SetErrorLevel 1
  Quit
ready:
  Pop $0
SectionEnd

!include "${__FILEDIR__}\upgrade-backup.nsh"
