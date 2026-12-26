"""Bearbeitet eine DOCX-Datei mit LibreOffice, mit eingeschalteter Änderungsverfolgung."""
import subprocess, sys, time, os, tempfile, shutil
sys.path += ['/usr/lib/python3/dist-packages', '/usr/lib/libreoffice/program']
src, dst, script = sys.argv[1:4]
if os.environ.get('LO_CHILD') is None and sys.executable != '/usr/bin/python3' and os.path.exists('/usr/bin/python3'):
    os.execve('/usr/bin/python3', ['/usr/bin/python3'] + sys.argv, {**os.environ, 'LO_CHILD': '1'})
import uno
from com.sun.star.beans import PropertyValue
prof = tempfile.mkdtemp()
pipe = 'p' + str(os.getpid())
p = subprocess.Popen(['soffice', '--headless', '--norestore', '--nologo', f'-env:UserInstallation=file://{prof}', f'--accept=pipe,name={pipe};urp;'], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
try:
    loc = uno.getComponentContext()
    res = loc.ServiceManager.createInstanceWithContext('com.sun.star.bridge.UnoUrlResolver', loc)
    for _ in range(120):
        try:
            ctx = res.resolve(f'uno:pipe,name={pipe};urp;StarOffice.ComponentContext'); break
        except Exception:
            time.sleep(0.5)
    desk = ctx.ServiceManager.createInstanceWithContext('com.sun.star.frame.Desktop', ctx)
    def pv(n, v):
        x = PropertyValue(); x.Name = n; x.Value = v; return x
    d = desk.loadComponentFromURL('file://' + src, '_blank', 0, (pv('Hidden', True),))
    d.RecordChanges = bool(script)
    t = d.Text
    def finde(s):
        q = d.createSearchDescriptor(); q.SearchString = s; q.SearchCaseSensitive = True
        r = d.findFirst(q)
        assert r is not None, s
        return r
    def ersetze(a, b): finde(a).setString(b)
    def fett(a): finde(a).CharWeight = 150.0
    def absatz_nach(a, neu):
        c = finde(a); cur = c.Text.createTextCursorByRange(c.End); cur.gotoEndOfParagraph(False)
        c.Text.insertControlCharacter(cur, 0, False); c.Text.insertString(cur, neu, False)
    def loesche_absatz(a):
        c = finde(a); cur = c.Text.createTextCursorByRange(c.Start); cur.gotoStartOfParagraph(False); cur.gotoEndOfParagraph(True)
        cur.setString('')
    def kommentar(a, s):
        r = finde(a); k = d.createInstance('com.sun.star.text.textfield.Annotation'); k.Content = s; k.Author = 'Lena'
        r.Text.insertTextContent(r, k, True)
    exec(script)
    d.storeToURL('file://' + dst, (pv('FilterName', 'MS Word 2007 XML'),))
    d.close(True)
finally:
    import signal; os.killpg(p.pid, signal.SIGKILL); p.wait(); shutil.rmtree(prof, ignore_errors=True)
