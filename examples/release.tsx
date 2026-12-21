import {
  App, Button, Column, Input, Row, Screen, Text, navigate, nextScreen, previousScreen,
  persist, signal, theme,
} from "@rattlenative/core";
import { Sidebar } from "./release/Sidebar";
import { TaskRows } from "./checklist/TaskRows";

const version = signal("Rattle Native 0.1.0");
const owner = signal("Desktop team");
const target = signal("Linux  •  x86_64");
const tasks = signal([]);
const draft = signal("");
const query = signal("");
persist(tasks, "release-desk");

theme({
  canvas: { bg: "#E8EDF4" },
  title: { size: 23, weight: "bold", border: "#E2E8F0" },
  marker: { bg: "#0D9488" },
  text: { size: 15, color: "#475569" },
  column: { bg: "#FFFFFF", padding: 0, gap: 12 },
  button: { bg: "#1E293B", hover: "#334155", color: "#F8FAFC", size: 14, padding: 12, radius: 10 },
  input: { bg: "#F1F5F9", color: "#0F172A", size: 15, radius: 10 },
  item: { bg: "#1E293B", color: "#FFFFFF", padding: 10, radius: 12 },
});

export default (
  <App title="Release desk" className="bg-white text-slate-900 rounded-3xl p-5 gap-4">
    <Row className="gap-5">
      <Sidebar key="nav" overview={() => navigate("overview")}
        tasks={() => navigate("tasks")} settings={() => navigate("settings")} />

      <Screen name="overview">
        <Column key="overview">
          <Column className="bg-teal-50 p-4 gap-2 rounded-2xl">
            <Text className="text-xs font-bold text-teal-700">RELEASE DETAILS</Text>
            <Text className="text-2xl font-bold text-slate-950">{version.value}</Text>
            <Text>{target.value}</Text>
            <Text>Owner   •   {owner.value}</Text>
          </Column>
          <Row className="gap-3">
            <Text className="bg-amber-100 p-3 rounded-xl text-amber-900 font-semibold text-center">
              {tasks.open} open
            </Text>
            <Text className="bg-slate-100 p-3 rounded-xl text-slate-700 font-semibold text-center">
              {tasks.done} completed
            </Text>
          </Row>
          <Button key="open" onClick={nextScreen} className="bg-teal-700 hover:bg-teal-800">Open checklist →</Button>
        </Column>
      </Screen>

      <Screen name="tasks">
        <Column key="checklist">
          <Text className="text-lg font-bold text-slate-900">Checklist   /   {version.value}</Text>
          <Row className="gap-2">
            <Input key="draft" bind={draft} placeholder="New task" />
            <Button key="add" onClick={() => tasks.push(draft)}
              className="w-20 bg-teal-700 hover:bg-teal-800">Add</Button>
          </Row>
          <Row className="gap-2">
            <Input key="search" bind={query} placeholder="Search tasks" />
            <Button key="clear" onClick={() => query.clear()} className="w-20">Clear</Button>
          </Row>
          <TaskRows key="rows" items={tasks} filter={query} />
          <Button key="back" onClick={previousScreen} className="bg-slate-100 text-slate-700 hover:bg-slate-200">
            ← Overview
          </Button>
        </Column>
      </Screen>

      <Screen name="settings">
        <Column key="settings">
          <Text className="text-lg font-bold text-slate-900">Release settings</Text>
          <Text>Release name</Text>
          <Input key="version" bind={version} />
          <Text>Owner</Text>
          <Input key="owner" bind={owner} />
          <Text>Target platform</Text>
          <Input key="target" bind={target} />
          <Text className="text-sm">Changes apply to this session.</Text>
          <Button key="done" onClick={() => navigate("overview")}
            className="bg-teal-700 hover:bg-teal-800">Done</Button>
        </Column>
      </Screen>
    </Row>
  </App>
);
