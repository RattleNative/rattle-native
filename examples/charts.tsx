import {
  App, BarChart, Button, Column, LineChart, Progress, Row, Text,
  collection, count, groupBy, request, signal, sum, theme,
} from "@rattlenative/core";

const sessions = collection("Session");
const weekdays = signal(5);
const week = signal(7);
const status = signal("Choose a period to load sample sessions");
const days = count(sessions);
const minutes = sum(sessions, "minutes");
const subjects = groupBy(sessions, "subject", { sum: "minutes" });
const goal = signal(480);

theme({
  canvas: { bg: "#E2E8F0" },
  title: { size: 24, weight: "bold", border: "#E2E8F0" },
  marker: { bg: "#0D9488" },
  button: { hover: "#115E59", radius: 10, padding: 10 },
  chart: { size: 12, height: 142 },
});

function WeeklyGoal({ current, target }: { current: number; target: number }) {
  return (
    <Column className="bg-teal-50 rounded-xl p-4 gap-2">
      <Text className="text-lg font-bold text-teal-950">{current} of {target} minutes</Text>
      <Progress value={current} max={target} className="h-2 bg-secondary text-primary rounded-lg" />
    </Column>
  );
}

export default (
  <App title="Study time" className="bg-white text-slate-900 rounded-3xl p-6 gap-3">
    <Row className="gap-2">
      <Button className="bg-primary text-primary-foreground" key="weekdays"
        onClick={() => request("loadStudyLog", { days: weekdays }, { sessions }, status)}>
        Weekdays
      </Button>
      <Button className="bg-primary text-primary-foreground" key="week"
        onClick={() => request("loadStudyLog", { days: week }, { sessions }, status)}>
        Full week
      </Button>
    </Row>
    <Text className="text-sm text-slate-600">{days.value} study days   •   {status.value}</Text>
    <WeeklyGoal key="goal" current={minutes.value} target={goal.value} />
    <Text className="font-semibold text-slate-900">Minutes per day</Text>
    <LineChart key="daily" data={sessions} xKey="day" dataKey="minutes" className="text-chart-1" />
    <Text className="font-semibold text-slate-900">Minutes by subject</Text>
    <BarChart key="subjects" data={subjects} xKey="key" dataKey="sum" className="text-chart-2" />
  </App>
);
