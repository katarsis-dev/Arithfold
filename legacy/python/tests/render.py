from pathlib import Path
from tempfile import TemporaryDirectory
from arithfold.desktop import Gtk,GLib,Workspace

app=Gtk.Application()
app.register()
with TemporaryDirectory() as d:
    w=Workspace(app,Path(d))
    w.demo()
    w.project.match()
    w.refresh()
    w.tabs.set_current_page(3)
    w.present()
    loop=GLib.MainLoop()
    GLib.timeout_add(650,loop.quit)
    loop.run()
    print(w.get_width(),w.get_height())
    snap=Gtk.Snapshot.new()
    Gtk.WidgetPaintable.new(w).snapshot(snap,w.get_width(),w.get_height())
    node=snap.to_node()
    texture=w.get_renderer().render_texture(node,None)
    repo=Path(__file__).resolve().parents[3]
    assert texture.save_to_png(str(repo/'.local/workspace.png'))
    w.project.close()
    w.destroy()
