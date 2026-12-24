import { App, Input, ScrollArea, Text, collection, count, persist, signal } from "@rattlenative/core";
import { DataTable } from "@rattlenative/ui";

const sessions = collection("Session");
const current = signal(0);
const search = signal("");
const total = count(sessions, { filter: search });
persist(sessions, "table");

export default (
  <App title="Study log">
    <Input key="search" bind={search} placeholder="Search by subject or day" />
    <ScrollArea key="schedule" className="flex-1">
      <DataTable items={sessions} paging="sqlite" bind={current}
        filter={search} visibleRows={6}
        columns={[
          { key: "subject", header: "Subject", weight: 6, editable: true, required: true, maxLength: 48 },
          { key: "minutes", header: "Minutes", weight: 3, editable: true, min: 1, max: 1440 },
          { key: "id", header: "Session ID", weight: 3 },
        ]} />
    </ScrollArea>
    <Text key="summary">Sessions · {total.value}</Text>
  </App>
);
