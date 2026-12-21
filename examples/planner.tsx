import {
  App, Button, Checkbox, Column, Input, List, Row, Text,
  collection, computed, count, groupBy, lookup, model, query, relation, request, requestRow, signal, theme,
} from "@rattlenative/core";

const projects = collection("Project");
const tags = collection("Tag");
const tasks = collection("WorkItem");
const project = signal("");
const tag = signal("");
const title = signal("");
const status = signal("Ready");
const search = signal("");
const order = signal(0);

model("planner", [projects, tags, tasks],
  relation(tasks, "project_id", projects),
  relation(tasks, "tag_id", tags),
);

const queue = query(tasks, {
  projectName: lookup("project_id", projects, "name"),
  tagLabel: lookup("tag_id", tags, "label"),
});

const matches = count(queue, { filter: search });
const finished = count(queue, { filter: search, status: "done" });
const remaining = computed(() => matches.value - finished.value);
const byProject = groupBy(queue, "projectName", { filter: search });
const byTag = groupBy(queue, "tagLabel", { filter: search });

theme({
  canvas: { bg: "#E2E8F0" },
  title: { size: 24, weight: "bold", border: "#E2E8F0" },
  marker: { bg: "#4F46E5" },
  input: { bg: "#F1F5F9", color: "#0F172A", radius: 10 },
  button: { bg: "#4338CA", hover: "#3730A3", color: "#FFFFFF", radius: 10, padding: 10 },
  item: { bg: "#1E293B", color: "#FFFFFF", padding: 12, radius: 10 },
});

export default (
  <App title="Project planner" className="bg-white text-slate-900 rounded-3xl p-6 gap-3">
    <Row className="gap-2">
      <Input key="project" bind={project} placeholder="Project" />
      <Input key="tag" bind={tag} placeholder="Tag" />
    </Row>
    <Row className="gap-2">
      <Input key="title" bind={title} placeholder="Task title" />
      <Button key="clear" className="w-20 bg-slate-600" onClick={() => title.clear()}>Clear</Button>
      <Button key="add" className="w-28" onClick={() => request("planTask",
        { project, tag, title, projects, tags, tasks }, { projects, tags, tasks }, status,
      )}>Add task</Button>
    </Row>
    <Text className="text-sm text-slate-600">New project and tag names are saved when you add a task.</Text>
    <Text key="status" className="text-sm text-indigo-800">{status.value}</Text>
    <Input key="search" bind={search} placeholder="Search tasks, projects or tags" />
    <Row className="gap-3">
      <Column className="gap-1 bg-indigo-50 rounded-xl p-3">
        <Text className="text-sm text-indigo-800">Tasks</Text>
        <Text key="total" className="text-2xl font-bold text-indigo-950">{matches.value}</Text>
      </Column>
      <Column className="gap-1 bg-amber-50 rounded-xl p-3">
        <Text className="text-sm text-amber-800">Open</Text>
        <Text key="remaining" className="text-2xl font-bold text-amber-950">{remaining.value}</Text>
      </Column>
      <Column className="gap-1 bg-teal-50 rounded-xl p-3">
        <Text className="text-sm text-teal-800">Complete</Text>
        <Text key="finished" className="text-2xl font-bold text-teal-950">{finished.value}</Text>
      </Column>
    </Row>
    <Row className="gap-3">
      <Column className="gap-2 bg-slate-100 rounded-xl p-3">
        <Text className="font-semibold text-indigo-800">By project</Text>
        <List key="projects" items={byProject} className="gap-1">
          {p => <Text>{p.key}   •   {p.completed}/{p.count}   •   {p.percent}%</Text>}
        </List>
      </Column>
      <Column className="gap-2 bg-slate-100 rounded-xl p-3">
        <Text className="font-semibold text-indigo-800">By tag</Text>
        <List key="tags" items={byTag} className="gap-1">
          {t => <Text>#{t.key}   •   {t.open} open</Text>}
        </List>
      </Column>
    </Row>
    <Row className="gap-2">
      <Button key="manual" onClick={() => order.set(0)}>Manual order</Button>
      <Button key="ascending" onClick={() => order.set(1)}>Project A–Z</Button>
      <Button key="descending" onClick={() => order.set(-1)}>Project Z–A</Button>
    </Row>
    <List key="tasks" items={queue} filter={search} orderBy="projectName" direction={order} className="gap-2">
      {task => (
        <Column>
          <Checkbox>{task.title}</Checkbox>
          <Row>
            <Text>{task.projectName}   •   #{task.tagLabel}</Text>
            <Button onClick={() => requestRow("retitle", task.id, { title }, status)}>Rename</Button>
            <Button onClick={task.up}>↑</Button>
            <Button onClick={task.down}>↓</Button>
          </Row>
        </Column>
      )}
    </List>
  </App>
);
