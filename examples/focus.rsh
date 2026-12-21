title Focus log
signal sessions = 0
computed minutes = sessions * 25
computed hours = minutes / 60
computed rest = minutes % 60
effect hours

text Focus minutes
value minutes
bind {hours} h {rest} min  •  Sessions logged  {sessions}
row
  key log button add sessions 1 + 25 min
  key reset button set sessions 0 Reset
end
