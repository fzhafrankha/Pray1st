# dmgbuild settings for the Pray1st installer window (Figma 26:97, content 960x636).
# bundle.sh passes -D app=<Pray1st.app> -D background=<HiDPI tiff> -D icon=<AppIcon.icns>.
# Text is English only: a DMG window cannot be localized.
app = defines["app"]  # noqa: F821 (injected by dmgbuild)

format = "UDZO"
files = [app]
symlinks = {"Applications": "/Applications"}
icon = defines["icon"]  # noqa: F821
background = defines["background"]  # noqa: F821
# No hide_extensions: it sets com.apple.FinderInfo on the bundle, which breaks
# `codesign --verify --strict` (Gatekeeper may call the app damaged). Finder hides ".app" by default.

default_view = "icon-view"
show_status_bar = False
show_tab_view = False
show_toolbar = False
show_pathbar = False
show_sidebar = False
# Bounds include the title bar (32 pt on macOS 26+ with the toolbar hidden): content is 960x636.
window_rect = ((240, 120), (960, 668))

# One icon size per Finder window: 128 gives the Applications folder its design size, and the
# app icon's 824/1024 tile then draws at ~103 px, the design's 104 px tile.
icon_size = 128
text_size = 16  # Finder's largest; the design titles are 17 px
# Icon centres in content coordinates, as in the design.
icon_locations = {"Pray1st.app": (247, 303), "Applications": (683, 303)}
