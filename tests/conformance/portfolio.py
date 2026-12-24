"""Build a nine-column synthetic table with a separate SQLite store."""
from contextlib import closing
from pathlib import Path
import sqlite3
import subprocess
import sys

run = Path(sys.argv[1]).resolve()
root = run / "portfolio"
assert not root.exists()
bundle = subprocess.check_output([run / "rtnc"], input="""title Project tracker
signal projects = collection Project id:number,days:number,lead:string,phase:string,priority:string,region:string,sprint:string,team:string,title:string
signal current = 0
signal search = ""
aggregate total = count projects search - - all
persist projects table
input search Filter projects
pagedTable projects search|current 6|title!required 4 Project|lead! 3 Lead|phase 3 Phase|priority 3 Priority|sprint 3 Sprint|region 3 Region|team 3 Team|days!min=1,max=365 3 Days|id 2 ID
bind Projects · {total}
""".encode(), timeout=15)
(run / "portfolio-grid.rshb").write_bytes(bundle)
subprocess.check_output([run / "reference", root, "--init"], input=bundle, timeout=15)
titles = ["Atlas", "Canopy", "Cedar", "Delta", "Ember", "Fjord", "Grove", "Halo", "Indigo", "Juniper", "Kite", "Lumen"]
with closing(sqlite3.connect(root / "table/projects.sqlite3")) as db, db:
    for i, title in enumerate(titles):
        db.execute("""INSERT INTO records
            (id,position,done,f0_days,f1_lead,f2_phase,f3_priority,f4_region,f5_sprint,f6_team,f7_title)
            VALUES(?,?,0,?,?,?,?,?,?,?,?)""", (
                201 + i, i, 10 + i, ["Mina", "Ren", "Iris", "Diego"][i % 4],
                ["Design", "Review", "Build"][i % 3], ["High", "Medium", "Low", "Medium"][i % 4],
                ["Taipei", "Tokyo", "Seoul", "Madrid"][i % 4], f"S{14 + i // 3}",
                ["Platform", "Studio", "Mobile"][i % 3], title))
    db.execute("UPDATE metadata SET last_id=212")
