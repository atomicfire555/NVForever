#include "MaterialRules.h"
#include <fstream>
#include <iostream>
#include <sstream>
using namespace MaterialRules;
int main(){ std::ifstream a("src/vegas_materials.txt"); std::stringstream b; b<<a.rdbuf(); Table T; std::string e; T.Load(b.str(),e); std::cerr<<e;
 std::ifstream c("cases.tsv"); std::string l; while(std::getline(c,l)){ std::vector<std::string> v; std::stringstream s(l); std::string x; while(std::getline(s,x,'\t')) v.push_back(x);
 MeshSignals g; g.MeshName=v[1].c_str(); g.IsWindowEnv=v[2]=="1"; g.IsRefraction=v[3]=="1"; g.IsDecal=v[4]=="1"; g.HasEnvMap=v[5]=="1"; g.HasEnvMask=g.HasEnvMap&&v[6]=="1"; g.EnvMapScale=g.HasEnvMap?std::stof(v[7]):0; g.HasSpecular=v[8]=="1"; g.HasMaterial=v[9]=="1"; if(g.HasMaterial){g.Glossiness=std::stof(v[10]);g.SpecularLuma=std::stof(v[11]);} g.IsEmissive=v[12]=="1";
 const Rule& r=T.Get(T.Resolve(Normalize(v[0].c_str()),g)); std::cout<<r.Name<<"\n"; } }
