import { App, Input, ScrollArea, Text, collection, count, persist, signal } from "@rattlenative/core";
import { DataTable } from "@rattlenative/ui";

const books = collection("Book");
const selected = signal(0);
const filter = signal("");
const matches = count(books, { filter });
persist(books, "table");

export default (
  <App title="Library explorer">
    <Input key="filter" bind={filter} placeholder="Search titles or authors" />
    <ScrollArea key="catalog" className="flex-1">
      <DataTable items={books} paging="sqlite" bind={selected}
        filter={filter} visibleRows={8}
        columns={[
          { key: "id", header: "ID", weight: 2 },
          { key: "title", header: "Title", weight: 6, editable: true, required: true, maxLength: 120 },
          { key: "author", header: "Author", weight: 3 },
          { key: "pages", header: "Pages", weight: 2, editable: true, min: 1, max: 5000 },
        ]} />
    </ScrollArea>
    <Text key="matches">Matches · {matches.value}</Text>
  </App>
);
