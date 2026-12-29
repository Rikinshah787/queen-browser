# Chooses the app as the default browser of this virtual Mac, like a person does.
set -x
app="/Applications/Queen Browser.app"
ditto "target/bundle/Queen Browser.app" "$app"
events() { osascript -e "tell application \"System Events\" to $1"; }
handler() { swift -e 'import AppKit; for s in ["http://a.example", "https://a.example"] { print(s, NSWorkspace.shared.urlForApplication(toOpen: URL(string: s)!)?.path ?? "-", NSWorkspace.shared.urlsForApplications(toOpen: URL(string: s)!).map(\.lastPathComponent)) }'; }
handler
open "$app"; sleep 6
screencapture -x 1-started.png
events 'get name of every process whose background only is false'
events 'tell process "Queen Browser" to get name of every menu item of menu 1 of menu bar item 2 of menu bar 1'
events 'tell process "Queen Browser" to click menu item "Set as Default Browser…" of menu 1 of menu bar item 2 of menu bar 1'
sleep 4
screencapture -x 2-asked.png
for p in CoreServicesUIAgent UserNotificationCenter "Queen Browser"; do
  events "tell process \"$p\" to get {name, title, description} of every button of every window"
  events "tell process \"$p\" to get value of every static text of every window"
done
events 'tell process "CoreServicesUIAgent" to click (first button of window 1 whose title contains "Queen")'
sleep 4
screencapture -x 3-chosen.png
handler
open "https://example.com/?from=another+program"; sleep 8
screencapture -x 4-link.png
sleep 20
screencapture -x 4b-link-later.png
events 'tell process "Queen Browser" to get name of every menu item of menu 1 of menu bar item "History" of menu bar 1'
pgrep -fl queen-browser
open -a Safari "https://example.com/?in=safari"; sleep 25
screencapture -x 6-safari.png
"$app/Contents/MacOS/queen-browser" --headless --pictures=pictures-headless https://example.com/
cp pictures-headless/1.png 7-headless.png
open "x-apple.systempreferences:com.apple.Desktop-Settings.extension"; sleep 8
screencapture -x 5-settings.png
true
