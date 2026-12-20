-- Elaborate a top whose package lives in another library.
-- RUN: downto elab --top work.top -g WIDTH=8 util=pkg.vhd work=rtl/top.vhd | FileCheck %s
-- CHECK: args: elab --top work.top -g WIDTH=8 util=pkg.vhd work=rtl/top.vhd
-- CHECK-NEXT: == input.vhd
-- CHECK-NEXT: == pkg.vhd 62 bytes 3 lines [package pkg is] [end package;]
-- CHECK-NEXT: == rtl/top.vhd 168 bytes 9 lines [library util;] [end architecture;]
-- FILE: pkg.vhd
package pkg is
  constant width : positive := 8;
end package;
-- FILE: rtl/top.vhd
library util;
use util.pkg.all;
entity top is
  generic (WIDTH : positive := width);
end entity;
-- CHECK-NOT: error
architecture rtl of top is
begin
end architecture;
