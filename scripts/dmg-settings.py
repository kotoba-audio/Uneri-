# Fenêtre d'installation macOS (réglages dmgbuild, voir package-macos.sh).
app = defines["app"]
files = [app]
symlinks = {"Applications": "/Applications"}
icon = defines["icon"]
background = defines["background"]
format = "UDZO"
# 660×420 points d'image, plus la barre de titre.
window_rect = ((200, 160), (660, 448))
default_view = "icon-view"
show_toolbar = show_sidebar = show_status_bar = show_pathbar = show_tab_view = False
icon_size = 112
text_size = 13
icon_locations = {"OpenRagnarock.app": (165, 235), "Applications": (495, 235)}
