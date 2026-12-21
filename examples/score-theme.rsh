title Match score
signal home = 0
signal away = 0
computed total = home + away

token ink #20243A
token paper #FFFEF9
token coral #F8654B
token cobalt #405ADC
token space 14
token round 16

style canvas bg=#E8E9F1
style panel bg=$paper color=$ink padding=24 gap=$space radius=24 max-w=560 font=Noto_Sans
style title color=$ink size=23 weight=bold border=#DADBE4
style marker bg=$coral
style row gap=10
style column padding=$space gap=12 radius=$round min-w=156
style @home bg=#FFE9DC
style @away bg=#E5EBFF
style text color=$ink size=16 weight=semibold text-align=center
style number size=76 weight=bold text-align=center
style @home.score color=#C33220
style @away.score color=$cobalt
style button padding=10 radius=10 size=15 bg=$paper color=$ink hover=#F4F4F2
style @home.actions.add bg=$coral color=$ink hover=#FF8469
style @away.actions.add bg=$cobalt color=$paper hover=#3246AE
style @total bg=$ink color=$paper padding=14 radius=12

component Controls point:event reset:event
  row
    key add button $point + 1
    key reset button $reset Reset
  end
end

component Team name:text score:number point:event reset:event
  column
    text $name
    key score value $score
    key actions use Controls point=$point reset=$reset
  end
end

row
  key home use Team name="Coral team" score=home point="add home 1" reset="set home 0"
  key away use Team name="Blue team" score=away point="add away 1" reset="set away 0"
end
key total bind Total points  •  {total}
