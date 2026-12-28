# try.sh DIR: opens a PDF in the app built in DIR and leaves picture.png. Fails when the app does not stay open.
set -eu
pdf="$PWD/website/crates/app/example.pdf"
case "$RUNNER_OS" in
  Linux)
    Xvfb :9 -screen 0 1300x880x24 & export DISPLAY=:9
    sleep 2
    dbus-run-session -- "$1/pdf-dragonfly" "$pdf" & app=$!
    sleep 25
    import -window root picture.png
    ;;
  macOS)
    "$1/bundle/macos/PDF Dragonfly.app/Contents/MacOS/pdf-dragonfly" "$pdf" & app=$!
    sleep 25
    screencapture -x picture.png
    ;;
  Windows)
    "$1/pdf-dragonfly.exe" "$(cygpath -w "$pdf")" & app=$!
    sleep 25
    powershell -NoProfile -Command '
      Add-Type -AssemblyName System.Windows.Forms, System.Drawing
      $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
      $p = New-Object System.Drawing.Bitmap $b.Width, $b.Height
      [System.Drawing.Graphics]::FromImage($p).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
      $p.Save("$PWD\picture.png")'
    ;;
esac
kill -0 "$app"
kill "$app"
