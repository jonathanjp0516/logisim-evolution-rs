package com.cburch.logisim.gui.start;

import com.cburch.logisim.circuit.*;
import com.cburch.logisim.comp.*;
import com.cburch.logisim.file.*;
import java.io.*;
import java.nio.file.*;
import java.util.*;

/** Each stdin line: FILE TAB FORMAT [TAB extra args...]; writes FILE.jports and FILE.jout. */
public class Batch {
  public static void main(String[] a) throws Exception {
    com.cburch.logisim.Main.headless = true;
    var in = new BufferedReader(new InputStreamReader(System.in));
    var stdout = System.out;
    String line;
    while ((line = in.readLine()) != null) {
      var p = line.split("\t");
      var f = new File(p[0]);
      var buf = new ByteArrayOutputStream();
      System.setOut(new PrintStream(buf, false));
      int code;
      try {
        if (p[1].equals("ports")) {
          var file = new Loader(null).openLogisimFile(f, new HashMap<>());
          var sb = new StringBuilder();
          for (var c : file.getCircuits()) {
            var lines = new ArrayList<String>();
            for (var comp : c.getNonWires()) {
              if (comp.getFactory().getName().equals("Text")) continue;
              var s = new StringBuilder(c.getName() + " " + comp.getFactory().getName() + " " + comp.getLocation() + ":");
              for (var e : comp.getEnds()) {
                s.append(" " + e.getLocation() + (e.getType() == EndData.INPUT_ONLY ? "i" : e.getType() == EndData.OUTPUT_ONLY ? "o" : "b") + e.getWidth().getWidth());
              }
              lines.add(s + "\n");
            }
            Collections.sort(lines);
            for (var s : lines) sb.append(s);
          }
          Files.writeString(Path.of(p[0] + ".jports"), sb.toString());
          code = 0;
        } else {
          var args = new ArrayList<String>(List.of("--tty", p[1]));
          args.add(p[0]);
          args.addAll(Arrays.asList(p).subList(2, p.length));
          code = TtyInterface.run(Startup.parseArgs(args.toArray(new String[0])));
        }
      } catch (Throwable t) {
        t.printStackTrace();
        code = 99;
      }
      System.out.flush();
      if (!p[1].equals("ports")) Files.writeString(Path.of(p[0] + ".jout"), buf + "exit " + code + "\n");
      stdout.println(code + "\t" + p[0]);
      stdout.flush();
    }
    System.exit(0);
  }
}
