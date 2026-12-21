import { Button, Column, Text, type Action } from "@rattlenative/core";

export function Sidebar({ overview, tasks, settings }: {
  overview: Action; tasks: Action; settings: Action;
}) {
  return (
    <Column className="w-32 bg-slate-900 rounded-2xl p-3 gap-2">
      <Text className="text-xs font-bold text-teal-300 p-2">WORKSPACE</Text>
      <Button key="overview" onClick={overview}>Overview</Button>
      <Button key="tasks" onClick={tasks}>Checklist</Button>
      <Button key="settings" onClick={settings}>Settings</Button>
    </Column>
  );
}
