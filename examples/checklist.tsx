import { App, Button, Input, Row, signal, persist, theme } from "@rattlenative/core";
import { Entry } from "./checklist/Entry";
import { Checklist } from "./checklist/Checklist";

const draft = signal("");
const query = signal("");
const tasks = signal([]);
persist(tasks, "release-checklist");

theme({
  canvas: { bg: "#E8EDF4" },
  marker: { bg: "#FBBF24" },
  title: { size: 22, weight: "bold", border: "#334155" },
  item: { bg: "#1E293B", color: "#F8FAFC", padding: 12, radius: 12 },
});

export default (
  <App title="Release checklist" className="bg-slate-900 text-white rounded-3xl p-6 gap-4">
    <Entry key="entry" draft={draft} submit={() => tasks.push(draft)} />
    <Row className="gap-3">
      <Input key="search" bind={query} placeholder="Search tasks" className="bg-slate-800 text-white rounded-xl" />
      <Button key="clear" onClick={() => query.clear()}
        className="bg-slate-700 hover:bg-slate-600 text-slate-100 rounded-xl">Clear</Button>
    </Row>
    <Checklist key="tasks" items={tasks} filter={query} />
  </App>
);
