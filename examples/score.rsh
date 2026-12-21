title Match score
signal home = 0
signal away = 0
computed total = home + away

component Controls point:event reset:event
  row
    key add button $point + 1
    key reset button $reset Reset
  end
end

component Team name:text score:number point:event reset:event
  column
    text $name
    value $score
    key actions use Controls point=$point reset=$reset
  end
end

row
  key home use Team name="Green team" score=home point="add home 1" reset="set home 0"
  key away use Team name="Blue team" score=away point="add away 1" reset="set away 0"
end
bind Total points  •  {total}
