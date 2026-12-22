title Reading log
signal book = ""
signal finished = 0
key book input book Book title
key done checkbox finished Finished reading
bind Title • {book}
bind Completed • {finished}
text Reading notes
text Chapter one
text Chapter two
text Chapter three
text Chapter four
text Chapter five
key edit input book Edit title
key clear button clear book Clear title
