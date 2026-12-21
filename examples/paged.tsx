import { App, Input, Row, Text, collection, count, persist, signal, theme } from "@rattlenative/core";
import { Badge, DataTable } from "@rattlenative/ui";

const books = collection("Book");
const selected = signal(0);
const filter = signal("");
const matches = count(books, { filter });
persist(books, "table");

theme({
  canvas: { bg: "#E2E8F0" },
  title: { size: 22, weight: "bold", border: "#DBE3ED" },
  marker: { bg: "#0F766E" },
  input: { bg: "#F8FAFC", color: "#0F172A", border: "#CBD5E1", padding: 10, radius: 8 },
  table: { accent: "#0F766E", hover: "#F0FDFA" },
});

export default (
  <App title="Library explorer" className="bg-white text-slate-900 rounded-3xl p-6 gap-4">
    <Input key="filter" bind={filter} placeholder="Search title or author" />
    <DataTable key="catalog" items={books} paging="sqlite" bind={selected} filter={filter}
      visibleRows={8} className="text-sm text-slate-800 border-slate-200"
      columns={[
        { key: "id", header: "ID", weight: 2 },
        { key: "title", header: "Title", weight: 6, editable: true, required: true, maxLength: 120 },
        { key: "author", header: "Author", weight: 3 },
        { key: "pages", header: "Pages", weight: 2, editable: true, min: 1, max: 5000 },
      ]} />
    <Row className="items-center gap-3">
      <Text key="matches" className="text-sm text-slate-600">Matches · {matches.value}</Text>
      <Badge key="selection" variant="secondary" className="w-44">Selected ID · {selected.value}</Badge>
    </Row>
    <Text className="text-sm text-slate-500">Double-click to edit. Ctrl+V pastes titles and pages. Ctrl+Z undoes a save.</Text>
  </App>
);
