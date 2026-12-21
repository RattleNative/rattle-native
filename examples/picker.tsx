import { App, Text, collection, persist, request, requestRow, signal, theme } from "@rattlenative/core";
import { Badge, Button, Card, CardTitle, CardDescription, Combobox, Command } from "@rattlenative/ui";

const books = collection("Reading");
const limit = signal(8);
const selected = signal(0);
const status = signal("Loading the sample resets all eight books");
persist(books, "picker");

theme({
  canvas: { bg: "#E2E8F0" },
  marker: { bg: "#0F766E" },
  title: { size: 22, weight: "bold", border: "#DBE3ED" },
});

export default (
  <App title="Reading desk" className="bg-background text-foreground rounded-3xl p-6 gap-4">
    <Card>
      <CardTitle>Current book</CardTitle>
      <CardDescription>Search by title or try a shortcut like “rcli”.</CardDescription>
      <Combobox key="book" items={books} labelKey="title" detailKey="star" orderBy="title" bind={selected}
        placeholder="Choose a book" searchPlaceholder="Find a title…" empty="No matching books" />
      <Badge key="selected" variant="secondary">Book ID · {selected.value}</Badge>
    </Card>
    <Card>
      <CardTitle>Favorites</CardTitle>
      <CardDescription>Press Ctrl+K to star or unstar a book.</CardDescription>
      <Command key="star" items={books} labelKey="title" detailKey="star" orderBy="star"
        trigger="Toggle favorite" searchPlaceholder="Find a book to star…"
        onSelect={book => requestRow("favorite", book.id, status)} />
      <Text key="status" className="text-sm text-muted-foreground">{status.value}</Text>
      <Button key="load" variant="outline" onClick={() => request("loadReading", { limit }, { entries: books }, status)}>
        Load sample library
      </Button>
    </Card>
  </App>
);
