import { Column, Text, type ListSignal, type StringSignal } from "@rattlenative/core";
import { TaskRows } from "./TaskRows";

export function Checklist({ items, filter }: { items: ListSignal; filter: StringSignal }) {
  return (
    <Column className="bg-slate-900 p-0 gap-3">
      <Text className="text-slate-300 text-sm font-medium">
        {items.open} open   •   {items.done} completed
      </Text>
      <TaskRows key="rows" items={items} filter={filter} />
    </Column>
  );
}
