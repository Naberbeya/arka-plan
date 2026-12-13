#!/bin/zsh
# Derler, "Arka Plan.app" ve sağ tık menüsünü kurar. Kaldırmak için: ./kur.command kaldir
set -e
cd "${0:A:h}"; export PATH="$HOME/.cargo/bin:$PATH"
APP="$HOME/Applications/Arka Plan.app"; IKILI="$APP/Contents/MacOS/arkaplan"
IS="$HOME/Library/Services/Arka Plan Olarak Ayarla.workflow"
if [[ "$1" == kaldir ]]; then
  [[ -x "$IKILI" ]] && "$IKILI" kapat ikisi
  rm -rf "$APP" "$IS"; /System/Library/CoreServices/pbs -flush
  echo "Kaldırıldı, önceki duvar kağıdı geri geldi."; exit 0
fi
cargo build --release
mkdir -p "$APP/Contents/MacOS"
cp target/release/arkaplan "$IKILI.yeni" && mv -f "$IKILI.yeni" "$IKILI"
cat > "$APP/Contents/Info.plist" <<'P'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>com.naberbeya.arkaplan</string>
<key>CFBundleName</key><string>Arka Plan</string>
<key>CFBundleExecutable</key><string>arkaplan</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>LSMinimumSystemVersion</key><string>26.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSDownloadsFolderUsageDescription</key><string>İndirilen videoları listelemek için.</string>
<key>NSDesktopFolderUsageDescription</key><string>Masaüstündeki videoları listelemek için.</string>
</dict></plist>
P
if [[ -f ikon/ikon.icns ]]; then
  mkdir -p "$APP/Contents/Resources"; cp ikon/ikon.icns "$APP/Contents/Resources/"
  plutil -replace CFBundleIconFile -string ikon "$APP/Contents/Info.plist"
fi
codesign --force --sign - "$APP"
"$IKILI" tazele
rm -rf "$IS"; mkdir -p "$IS/Contents"
/usr/bin/python3 - "$IS" <<'P'
import plistlib, sys, uuid
w = sys.argv[1] + '/Contents/'
plistlib.dump({'NSServices': [{
    'NSBackgroundColorName': 'background', 'NSIconName': 'NSActionTemplate',
    'NSMenuItem': {'default': 'Arka Plan Olarak Ayarla'}, 'NSMessage': 'runWorkflowAsService',
    'NSRequiredContext': {'NSApplicationIdentifier': 'com.apple.finder'},
    'NSSendFileTypes': ['public.movie', 'org.matroska.mkv', 'dyn.ah62d4rv4ge804450', 'org.webmproject.webm']}]},
    open(w + 'Info.plist', 'wb'))
U = lambda: str(uuid.uuid4()).upper()
eylem = {
    'ActionBundlePath': '/System/Library/Automator/Run Shell Script.action', 'ActionName': 'Run Shell Script',
    'ActionParameters': {'CheckedForUserDefaultShell': True, 'inputMethod': 1, 'shell': '/bin/zsh', 'source': '',
        'COMMAND_STRING': 'ARKAPLAN_BILDIR=1 "$HOME/Applications/Arka Plan.app/Contents/MacOS/arkaplan" ikisi "$1" || true'},
    'AMAccepts': {'Container': 'List', 'Optional': True, 'Types': ['com.apple.cocoa.string']},
    'AMProvides': {'Container': 'List', 'Types': ['com.apple.cocoa.string']},
    'AMActionVersion': '2.0.3', 'AMApplication': ['Automator'],
    'AMParameterProperties': {k: {} for k in ('CheckedForUserDefaultShell', 'COMMAND_STRING', 'inputMethod', 'shell', 'source')},
    'BundleIdentifier': 'com.apple.RunShellScript', 'CFBundleVersion': '2.0.3', 'Class Name': 'RunShellScriptAction',
    'CanShowSelectedItemsWhenRun': False, 'CanShowWhenRun': True, 'Category': ['AMCategoryUtilities'],
    'InputUUID': U(), 'OutputUUID': U(), 'UUID': U(), 'UnlocalizedApplications': ['Automator'],
    'arguments': {}, 'conversionLabel': 0, 'isViewVisible': 1, 'location': '309.0:305.0'}
F = 'com.apple.Automator.fileSystemObject'; N = 'com.apple.Automator.nothing'
plistlib.dump({'AMApplicationBuild': '534', 'AMApplicationVersion': '2.10', 'AMDocumentVersion': '2', 'connectors': {},
    'actions': [{'action': eylem, 'isViewVisible': 1}],
    'workflowMetaData': {'applicationBundleIDsByPath': {}, 'applicationPaths': [],
        'inputTypeIdentifier': F, 'outputTypeIdentifier': N, 'serviceInputTypeIdentifier': F, 'serviceOutputTypeIdentifier': N,
        'serviceApplicationBundleID': 'com.apple.finder', 'serviceApplicationPath': '/System/Library/CoreServices/Finder.app',
        'presentationMode': 15, 'processesInput': False, 'serviceProcessesInput': False,
        'systemImageName': 'NSActionTemplate', 'useAutomaticInputType': False,
        'workflowTypeIdentifier': 'com.apple.Automator.servicesMenu'}}, open(w + 'document.wflow', 'wb'))
P
/System/Library/CoreServices/pbs -flush; /System/Library/CoreServices/pbs -update
echo "Kuruldu: ~/Applications/Arka Plan.app"
