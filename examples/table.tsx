import { App, Input, Row, Text, collection, count, persist, request, signal, theme } from "@rattlenative/core";
import { Badge, Button, DataTable } from "@rattlenative/ui";

const books = collection("Book");
const selected = signal(0);
const filter = signal("");
const order = signal(1);
const summary = signal("");
const status = signal("Load the sample to get started");
const matches = count(books, { filter });
persist(books, "table");

theme({
  canvas: { bg: "#E2E8F0" },
  marker: { bg: "#0F766E" },
  title: { size: 22, weight: "bold", border: "#DBE3ED" },
  input: { bg: "#F8FAFC", color: "#0F172A", border: "#CBD5E1", padding: 10, radius: 8 },
  table: { accent: "#0F766E", hover: "#F0FDFA" },
});

export default (
  <App title="Library catalog" className="bg-white text-slate-900 rounded-3xl p-6 gap-4">
    <Row className="gap-3">
      <Input key="filter" bind={filter} placeholder="Search title or author" />
      <Button key="load" className="w-36" onClick={() => request("browse", { order }, { books, summary }, status)}>
        Load sample
      </Button>
    </Row>
    <DataTable key="catalog" items={books} bind={selected} filter={filter}
      visibleRows={6} orderBy="title" className="text-sm text-slate-800 border-slate-200"
      columns={[
        { key: "title", header: "Title", weight: 5 },
        { key: "author", header: "Author", weight: 3 },
        { key: "pages", header: "Pages", weight: 2 },
      ]} />
    <Row className="items-center gap-3">
      <Text key="matches" className="text-sm text-slate-600">{matches.value} books</Text>
      <Badge key="selection" variant="secondary" className="w-40">Selected ID · {selected.value}</Badge>
    </Row>
    <Text className="text-sm text-slate-500">Click a column to sort. Use ↑ and ↓ to select a book.</Text>
    <Text key="status" className="text-xs text-slate-500">{status.value}</Text>
  </App>
);
