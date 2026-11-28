import sqlite3,pathlib,unittest
root=pathlib.Path(__file__).resolve().parents[1]
class Workflow(unittest.TestCase):
 def test_schema_and_claim(self):
  db=sqlite3.connect(':memory:')
  db.executescript("CREATE TABLE tasks(id INTEGER PRIMARY KEY,agent TEXT,prompt TEXT,skills TEXT,status TEXT DEFAULT 'queued');")
  db.executescript((root/'src/schema.sql').read_text())
  db.executescript("INSERT INTO tasks(id,agent,prompt,skills) VALUES(1,'claude','model','[]'),(2,'codex','script','[]'); INSERT INTO dependencies VALUES(2,1); INSERT INTO task_resources VALUES(1,'weapon'),(2,'weapon');")
  sql=(root/'src/main.rs').read_text().split('SELECT id,agent,prompt,skills FROM tasks WHERE status=')[1].split('"')[0]
  q='SELECT id,agent,prompt,skills FROM tasks WHERE status='+sql
  self.assertEqual(db.execute(q,(0,)).fetchone()[0],1)
  db.execute("UPDATE tasks SET status='running' WHERE id=1");self.assertIsNone(db.execute(q,(1,)).fetchone())
  db.execute("UPDATE tasks SET status='failed' WHERE id=1");self.assertIsNone(db.execute(q,(0,)).fetchone())
  db.execute("UPDATE tasks SET status='completed' WHERE id=1");self.assertEqual(db.execute(q,(0,)).fetchone()[0],2)
  with self.assertRaises(sqlite3.IntegrityError):db.execute('INSERT INTO dependencies VALUES(1,2)')
if __name__=='__main__':unittest.main()
