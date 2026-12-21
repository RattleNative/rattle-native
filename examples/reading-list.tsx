import { App, Button, Checkbox, Column, Input, List, Row, Text, collection, request, requestRow, signal, theme } from "@rattlenative/core";

const entries = collection("Reading");
const limit = signal(3);
const filter = signal("");
const draft = signal("");
const status = signal("Load the sample to start");

theme({
  canvas: { bg: "#E8EDF4" },
  title: { size: 23, weight: "bold", border: "#E2E8F0" },
  marker: { bg: "#0D9488" },
  input: { bg: "#F1F5F9", color: "#0F172A", radius: 10 },
  button: { bg: "#0F766E", hover: "#115E59", color: "#FFFFFF", radius: 10, padding: 10 },
  item: { bg: "#1E293B", color: "#FFFFFF", padding: 12, radius: 12 },
});

export default (
  <App title="Reading list" className="bg-white text-slate-900 rounded-3xl p-6 gap-3">
    <Row className="gap-2">
      <Input key="filter" bind={filter} placeholder="Filter by title or author" />
      <Button key="load" className="w-40" onClick={() => request("loadReading", { limit }, { entries }, status)}>Load sample</Button>
    </Row>
    <Input key="draft" bind={draft} placeholder="New title for Rename" />
    <Row className="items-center gap-2 rounded-xl bg-teal-50 p-3">
      <Text className="text-sm text-teal-900 font-semibold">{entries.done} read   •   {entries.open} unread</Text>
      <Text className="text-sm text-teal-800">{status.value}</Text>
    </Row>
    <List key="shelf" items={entries} filter={filter} className="gap-3">
      {book => (
        <Column>
          <Checkbox>{book.star}  {book.title}</Checkbox>
          <Text>{book.author}</Text>
          <Row>
            <Button onClick={() => requestRow("favorite", book.id, status)}>Toggle star</Button>
            <Button onClick={() => requestRow("rename", book.id, { title: draft }, status)}>Rename</Button>
            <Button onClick={() => requestRow("deleteBook", book.id, status)}>Delete</Button>
          </Row>
        </Column>
      )}
    </List>
  </App>
);
