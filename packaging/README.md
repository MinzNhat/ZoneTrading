# Packaging

Release builds: the Windows installer (Inno Setup), the Android APK and the web bundle.

Migration phase 11 moves the scripts from the previous repository here. Signing material is
never committed: CI reads the Android keystore and the Windows signing certificate from
repository secrets.
