struct Pixel {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec4f,
    @location(2) dist: vec4f,
    @location(3) style: vec4f,
    @location(4) end: vec4f,
    @location(5) grad: vec4f,
}
@group(0) @binding(0) var art: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;
@vertex fn vertex(@location(0) xy:vec4f,@location(1) color:vec4f,@location(2) dist:vec4f,
    @location(3) style:vec4f,@location(4) end:vec4f,@location(5) grad:vec4f)->Pixel {
    return Pixel(vec4f(xy.xy,0.,1.),xy.zw,color,dist,style,end,grad);
}
@fragment fn fragment(p:Pixel)->@location(0) vec4f {
    if p.style.w>5.5 {
        let d=length(vec2f(p.uv.x-clamp(p.uv.x,0.,p.style.y),p.uv.y))-p.style.x;
        let aa=max(0.001,length(vec2f(dpdx(p.uv.y),dpdy(p.uv.y))));
        return vec4f(p.color.rgb,p.color.a*clamp(0.5-d/aa,0.,1.));
    }
    if p.style.w>4.5 {
        return vec4f(p.color.rgb,p.color.a*max(0.,1.-length(2.*p.uv-1.)));
    }
    if p.style.w>3.5 {
        let size=vec2f(textureDimensions(art));
        let center=p.position.xy*4.;
        let sum=textureSampleLevel(art,linear_sampler,(center+vec2f(-1.,-1.))/size,0.)
               +textureSampleLevel(art,linear_sampler,(center+vec2f(1.,-1.))/size,0.)
               +textureSampleLevel(art,linear_sampler,(center+vec2f(-1.,1.))/size,0.)
               +textureSampleLevel(art,linear_sampler,(center+vec2f(1.,1.))/size,0.);
        return vec4f(sum.rgb*0.25,1.);
    }
    if p.style.w>2.5 {
        let size=vec2f(textureDimensions(art))*p.grad.z;
        let q=abs(p.dist.xy)-p.dist.zw+p.style.x;
        let d=length(max(q,vec2f(0.)))+min(max(q.x,q.y),0.)-p.style.x;
        let n=select(select(vec2f(0.,1.),vec2f(1.,0.),q.x>q.y),max(q,vec2f(0.))/max(0.001,length(max(q,vec2f(0.)))),max(q.x,q.y)>0.);
        let scale=p.grad.w;
        let t=clamp(1.+d/(24.*scale),0.,1.);
        let offset=-sign(p.dist.xy)*n*(1.-sqrt(max(0.,1.-t*t)))*p.style.z*(127./255.);
        let uv=(p.position.xy+offset)/size;
        var sampleColor=textureSampleLevel(art,linear_sampler,uv,0.).rgb;
        if p.style.y>0.01 {
            // Equal-probability Gaussian rings, rotated to avoid a fixed grid of ghost images.
            var acc=vec3f(0.);
            var dir=vec2f(1.,0.);
            for(var i=0;i<32;i++){
                let radius=sqrt(-2.*log(1.-(f32(i)+0.5)/32.));
                acc+=textureSampleLevel(art,linear_sampler,uv+dir*radius*p.style.y/size,0.).rgb;
                dir=mat2x2f(-0.737369,0.67549,-0.67549,-0.737369)*dir;
            }
            sampleColor=acc/32.;
        }
        let luma=dot(sampleColor,vec3f(0.213,0.715,0.072));
        let saturated=clamp(mix(vec3f(luma),sampleColor,1.3),vec3f(0.),vec3f(1.));
        let sheen=(0.12*max(0.,1.-(p.uv.x+p.uv.y)*2.4)+0.045*max(0.,(p.uv.x+p.uv.y-1.6)*2.5));
        let edge=exp(min(0.,d)/(2.6*scale))*(0.17-0.26*p.uv.y);
        let base=mix(saturated,p.color.rgb,p.color.a);
        let gloss=min(1.,p.color.a*2.)*(sheen+edge);
        return vec4f(base+gloss*select(base,1.-base,gloss>0.),clamp(0.5-d,0.,1.));
    }
    if p.style.w>2.1 {
        let mask=textureSampleLevel(art,linear_sampler,p.uv,0.);
        let shade=min(0.92,mask.b*1.45)*(1.-mask.a);
        let total=mask.a+shade;
        return vec4f((p.color.rgb*mask.a+vec3f(0.025,0.075,0.18)*shade)/max(0.001,total),total*p.color.a);
    }
    if p.style.w>1.5 {return textureSampleLevel(art,linear_sampler,p.uv,0.) * p.color;}
    let t=clamp((dot(p.dist.xy,p.grad.xy)+0.5-p.grad.z)/max(0.00001,p.grad.w-p.grad.z),0.,1.);
    let col=mix(p.color,p.end,t);
    if p.style.w < -0.5 {
        let q=abs(p.dist.xy)-p.dist.zw+p.style.x;
        let inside=length(max(q,vec2f(0.)))+min(max(q.x,q.y),0.)-p.style.x;
        let o=abs(p.dist.xy-vec2f(0.,p.grad.x))-p.dist.zw+p.style.x;
        let d=length(max(o,vec2f(0.)))+min(max(o.x,o.y),0.)-p.style.x-p.grad.y;
        let a=(0.5-0.5*tanh(1.6*d/p.style.z))*clamp(0.5+inside,0.,1.);
        return vec4f(p.color.rgb,p.color.a*a);
    }
    if p.style.w<0.5 {return col;}
    let q=abs(p.dist.xy)-p.dist.zw+p.style.x;
    let d=length(max(q,vec2f(0.)))+min(max(q.x,q.y),0.)-p.style.x;
    let feather=max(0.001,fwidth(d));
    var coverage=1.;
    if p.style.z>0. {
        let sigma=p.style.z*0.5;
        coverage=0.5-0.5*tanh(0.8*d/max(0.01,sigma));
    } else if p.style.x>0. || p.style.y>0. {
        coverage=clamp(0.5-d/feather,0.,1.);
        if p.style.y>0. {coverage*=clamp(0.5+(d+p.style.y)/feather,0.,1.);}
    }
    return vec4f(col.rgb,col.a*coverage);
}
