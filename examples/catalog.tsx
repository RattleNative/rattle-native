import { App, Button, Column, Input, List, Row, Text, request, signal, theme } from "@rattlenative/core";

const query = signal("Rust");
const limit = signal(3);
const total = signal(0);
const summary = signal("Search the local collection.");
const results = signal([]);
const status = signal("Idle");

theme({
  canvas: { bg: "#E8EDF4" },
  title: { size: 23, weight: "bold", border: "#E2E8F0" },
  marker: { bg: "#0D9488" },
  text: { color: "#475569", size: 15 },
  input: { bg: "#F1F5F9", color: "#0F172A", radius: 10 },
  button: { bg: "#E2E8F0", hover: "#CBD5E1", color: "#0F172A", padding: 10, radius: 10 },
  item: { bg: "#1E293B", color: "#FFFFFF", padding: 14, radius: 12 },
});

export default (
  <App title="Reading room" className="bg-white text-slate-900 rounded-3xl p-6 gap-4">
    <Row className="gap-3">
      <Input key="query" bind={query} placeholder="Search book titles" />
      <Button key="search" className="bg-teal-700 hover:bg-teal-800 text-white"
        onClick={() => request("search", { query, limit }, { matches: total, summary, titles: results }, status)}>
        Search
      </Button>
    </Row>
    <Row className="items-center gap-2">
      <Text className="font-medium">Result limit   {limit.value}</Text>
      <Button key="less" onClick={() => limit.add(-1)} className="w-10">−</Button>
      <Button key="more" onClick={() => limit.add(1)} className="w-10">+</Button>
    </Row>
    <Column className="bg-teal-50 p-4 gap-2 rounded-xl">
      <Text className="text-teal-900 font-semibold">{summary.value}</Text>
      <Text key="status" className="text-sm text-teal-800">{status.value}</Text>
    </Column>
    <List key="books" items={results} className="gap-2">
      {book => <Text>{book.text}</Text>}
    </List>
    <Text className="text-sm">Matches   {total.value}    •    Displayed   {results.open}</Text>
  </App>
);
