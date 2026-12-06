The iOS app's holidays.xml is preserved as ios-holidays.xml. The Android
res/xml/holidays.xml is preserved as android-holidays.xml. holidays.csv expands
the iOS ranges (including 2011-12-31) and Android year elements 2016–2020;
iOS takes precedence for overlapping 2014–2015 because the files disagree.
Names are the source group names, including for working days. Android provider
uses type 1 for working days and 2 for holidays, and isHoliday=1 for both.
Unlisted dates are unknown, including ordinary dates within a covered year.
Known upstream address, recorded only: https://resource.smartisan.com/apps/calendar/holidays.xml
